//! Loads the model and lends it out. RustingStrata's model borrows the open file, so everything
//! stays on this function's stack, on one thread, until the caller is done.

use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{ensure, Context, Result};
use rusting_strata::gguf::{Gguf, MoeOptions};
use rusting_strata::gpu_model::{gpu_weight_types, GpuModel};
use rusting_strata::model::Model;
use rusting_strata::tokenizer::Tokenizer;
use rusting_strata::{backend, cpu_worker, host_attn};

use crate::families::{self, Family};
use crate::free_vram::free_vram_mib;
use crate::loading::{self, Step};
use crate::room::load_with_room;
use crate::{card_code, measured, Config};

/// What a loaded model is made of.
pub struct Loaded<'l, 'm> {
    pub gpu: &'l mut GpuModel<'m>,
    pub tokenizer: &'l Tokenizer,
    /// How to talk to it.
    pub family: &'static dyn Family,
    /// Its layers, and the experts in each.
    pub shape: (usize, usize),
}

/// Only the model's step for a word and its guess is recorded as a CUDA graph. That is nearly all of
/// the gain for 15 MiB of RAM; recording everything took up to 180 MiB.
const GRAPH_FOR: &str = "main2";
/// RustingStrata's pinned staging ring is 64 MiB; 8 MiB keeps expert copies moving and leaves
/// the rest of the RAM to the laptop.
const RING_MIB: &str = "8";
/// Threads that wait sleep instead of spinning: half the processor load, and faster, because the
/// others get higher clocks.
const QUIET: [(&str, &str); 2] = [("STRATA_QUIET_WAIT", "1"), ("STRATA_CUDA_WAIT", "blocking")];

/// Experts are swapped after every step (a word and its guess) instead of every 8 tokens, but only for
/// clearly more needed ones: they are on the card sooner, with little more copying.
const SWAP_EVERY: usize = 2;
const SWAP_RULE: &str = "0.95 2 3";

/// RustingStrata reads these from the environment while it loads. Call it once, before anything
/// else of it.
fn prepare(config: &Config) {
    std::env::remove_var("STRATA_NO_GRAPH");
    std::env::set_var("STRATA_GRAPH_FOR", GRAPH_FOR);
    std::env::set_var("STRATA_SWAP_RULE", format!("{SWAP_EVERY} {SWAP_RULE}"));
    std::env::set_var("STRATA_RING_MIB", RING_MIB);
    // Guessing ahead in chats with pictures (`gpu_model/picture_guess.rs`). 0 to compare with how it was.
    if std::env::var_os("STRATA_PICTURE_GUESS").is_none() {
        std::env::set_var("STRATA_PICTURE_GUESS", "1");
    }
    for (name, value) in QUIET {
        std::env::set_var(name, value);
    }
    std::env::set_var("STRATA_KV_K", &config.cache_type_k);
    std::env::set_var("STRATA_KV_V", &config.cache_type_v);
    std::env::remove_var("STRATA_KV");
    std::env::remove_var("STRATA_KV_Q8");
    if config.cache_type_k == config.cache_type_v {
        std::env::set_var("STRATA_KV", &config.cache_type_k);
    }
    if config.cache_type_k == "q8" || config.cache_type_v == "q8" {
        std::env::set_var("STRATA_KV_Q8", "1");
    }
    std::env::set_var("STRATA_NO_UPDATE_CHECK", "1");
    card_code::look_beside_program();
    std::env::remove_var("STRATA_SPEC_SNAP");
    host_attn::set_kv_host(None);
    cpu_worker::set_tail_skip(0);
}

/// The GGUF file opened the way the loader opens it, without the graphics card.
pub fn open_gguf(path: &Path) -> Result<Gguf> {
    let options = MoeOptions {
        arena: false,
        pin: false,
        prefill_cpu: false,
        cpu_frac: None,
        host_share: 0,
        no_fused: false,
        defer_preload: false,
    };
    Gguf::open_with_moe_options(path, options)
}

/// The tokenizer alone, without the graphics card: for tests that compare prompts.
pub fn tokenizer_from_file(path: &Path) -> Result<Tokenizer> {
    Ok(Tokenizer::from_gguf(&open_gguf(path)?)?)
}

/// String bytes held in the GGUF metadata, tokenizer tables included.
fn meta_strings_bytes(file: &Gguf) -> usize {
    fn value(v: &rusting_strata::gguf::Value) -> usize {
        match v {
            rusting_strata::gguf::Value::Str(s) => s.len() + 24,
            rusting_strata::gguf::Value::Arr(a) => a.iter().map(value).sum::<usize>() + a.len() * 32,
            _ => 0,
        }
    }
    file.meta.values().map(value).sum()
}

/// Loads the model and calls `work` with it. Everything is given back when `work` returns.
pub fn with_model<T>(config: &Config, work: impl FnOnce(Loaded<'_, '_>) -> Result<T>) -> Result<T> {
    with_model_watched(config, |_| true, work)
}

/// The same, and `watch` hears how loading goes on. When it answers `false`, loading is given up
/// (`loading.rs`).
pub fn with_model_watched<T>(
    config: &Config,
    watch: impl Fn(Step) -> bool + 'static,
    work: impl FnOnce(Loaded<'_, '_>) -> Result<T>,
) -> Result<T> {
    ensure!(config.model.is_file(), "the model file was not found");
    prepare(config);
    // Only the first call in a process counts.
    let _ = rayon::ThreadPoolBuilder::new().num_threads(config.threads).build_global();

    let debug = std::env::var_os("ANVILLM_DEBUG_TIMING").is_some();
    let awake = crate::power::awake();
    let begin = Instant::now();
    let mut file = open_gguf(&config.model)?;
    let file_time = begin.elapsed();
    let family = families::of(&file)?;
    let tokenizer = Tokenizer::from_gguf(&file)?;
    // The tokenizer holds what it needs; the merge and type tables are not read again.
    file.forget_tokenizer_extras();
    let started = Instant::now();
    let model = Model::load(&file)?;
    let shape = (model.cfg.n_layer, model.cfg.n_expert);
    let model_time = started.elapsed();
    let free_before = free_vram_mib();
    let mut cuda_before: Option<usize> = None;
    let (mut open_time, mut gpu_time) = (Duration::ZERO, Duration::ZERO);
    let watching = loading::tell(watch);
    let (mut gpu, room) = load_with_room(config.expert_mib, measured::rest(config), free_before, |careful| {
        let started = Instant::now();
        let cards = backend::open_all(Some("cuda"), &[0])?;
        cuda_before = cards.first().and_then(|card| card.mem_info().ok()).map(|(free, _)| free >> 20);
        for card in &cards {
            card.preflight(&gpu_weight_types(&file), false)?;
        }
        open_time = started.elapsed();
        // Would refuse everything that comes after the experts, when they fill the card on purpose.
        backend::set_margin_floor(careful);
        let free = [config.free_vram_mib << 20];
        let started = Instant::now();
        let loaded = GpuModel::load_split_from(
            &model, cards, config.context, config.chunk, &free, None, config.drafts, 1, None, 0,
        )
        .context("the model did not fit on the graphics card");
        gpu_time = started.elapsed();
        loaded
    })?;
    drop(watching);
    if debug {
        let free_after = free_vram_mib();
        let (built, stash, parked) = gpu.host_memory();
        eprintln!(
            "[mem] built {:.1} MiB, system-prompt stash {:.1} MiB, parked {:.1} MiB; \
             GGUF metadata strings about {:.1} MiB",
            built as f64 / 1048576.0, stash as f64 / 1048576.0, parked as f64 / 1048576.0,
            meta_strings_bytes(&file) as f64 / 1048576.0,
        );
        eprintln!(
            "[load] file {:.2} s, model {:.2} s, cards {:.2} s, gpu {:.2} s, total {:.2} s",
            file_time.as_secs_f64(), model_time.as_secs_f64(), open_time.as_secs_f64(),
            gpu_time.as_secs_f64(), begin.elapsed().as_secs_f64(),
        );
        eprintln!(
            "[room] free before {free_before:?} MiB (nvidia-smi), cuda heap free before {cuda_before:?} MiB, \
             first {:?} MiB, used {:?} MiB, fixed {}, tries {}, free after {free_after:?} MiB",
            room.first, room.used, config.expert_mib.is_some(), room.tries,
        );
    }
    gpu.short = 32;
    gpu.cache_ram = config.kept_chats_mib << 20;
    // No host copy of the system-prompt stash (64 MiB): the start file restores it when a prompt
    // cannot continue the state in the card.
    gpu.host_stash_off = true;
    // Quick swaps, and the last answer's hot experts are kept while a
    // prompt is read. Best after long texts and for several tools in a row.
    gpu.adapt_every = SWAP_EVERY;
    gpu.adapt_swaps = 64;
    gpu.keep_decode_set = true;
    drop(awake);
    let result = work(Loaded { gpu: &mut gpu, tokenizer: &tokenizer, family, shape });
    // The experts that were used most are on the card from the next start on. It holds counts, no text.
    if let Some(cache) = &gpu.cache {
        let _ = cache.save_profile();
    }
    result
}
