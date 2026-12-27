//! RustingStrata's model on the graphics card.

use std::path::Path;
use std::time::Duration;

use anyhow::Result;
use rusting_strata::copy_guess::CopyGuesses;
use rusting_strata::expert_observe::ExpertObserver;
use rusting_strata::gpu_model::GpuModel;
use rusting_strata::ops::Sampler;
use rusting_strata::term;
use rusting_strata::vision::{use_gpu, VisionProjector};

use super::{Between, Counts, Runner, Seen};
use crate::pictures::Rows;
use crate::prompt::Prompt;

/// The one chat that this engine has at a time.
const SLOT: usize = 0;
const OWNER: u64 = 0;

fn has_free(model: &GpuModel<'_>, need: usize) -> bool {
    model.gpu.mem_info().is_ok_and(|(free, _)| free >= need)
}

impl Runner for GpuModel<'_> {
    fn read(&mut self, prompt: &Prompt, between: Between) -> Result<(Vec<f32>, usize)> {
        self.prefill_cached_with(&prompt.tokens, prompt.start, prompt.history, &mut |_| between(term::reuse_progress()))
    }

    fn read_pictures(&mut self, prompt: &Prompt, rows: &[Rows], between: Between) -> Result<(Vec<f32>, usize)> {
        let shown = prompt.shown()?;
        self.prefill_image_cached_with(&shown.layout, rows, &shown.ids, prompt.start, prompt.history, &mut |_| {
            between(term::reuse_progress())
        })
    }

    fn known(&self, prompt: &Prompt) -> usize {
        self.cached_image_prefix(&prompt.tokens, prompt.history)
    }

    fn goes_on(&self, prompt: &Prompt) -> bool {
        self.prefix_reuses(&prompt.tokens, prompt.history)
    }

    fn step(&mut self, next: u32, row: usize, guesses: usize, sampler: &mut Sampler) -> Result<(Vec<u32>, u32, usize)> {
        let most = self.k;
        self.k = most.min(guesses);
        let step = self.spec_step(next, row, sampler);
        self.k = most;
        step
    }

    fn copy_step(
        &mut self,
        copies: &mut CopyGuesses,
        next: u32,
        row: usize,
        left: usize,
        guesses: usize,
        sampler: &mut Sampler,
    ) -> Result<(Vec<u32>, u32, usize)> {
        let most = self.k;
        self.k = most.min(guesses);
        let step = self.copy_spec_step(copies, next, row, left, sampler);
        self.k = most;
        step
    }

    fn force(&mut self, token: u32, row: &mut usize) -> Result<Vec<f32>> {
        self.force_tokens(&[token], row)
    }

    fn keep(&mut self, fed: &[u32], row: usize, drop: usize) -> Result<()> {
        self.keep_reply(fed, row, drop)
    }

    fn text_again(&mut self) -> Result<()> {
        GpuModel::text_again(self)
    }

    /// The start text is the same for every chat; it must leave the experts' routing counts and
    /// placement as they were, or a start that read it and one that restored it would place different
    /// experts (and round differently). So the cache is held still during this read.
    fn read_start(&mut self, tokens: &[u32], start: usize, between: Between) -> Result<()> {
        let adapt = self.adapt_every;
        self.adapt_every = 0;
        let still = self.cache.as_ref().map(|cache| cache.still);
        if let Some(cache) = self.cache.as_mut() {
            cache.still = true;
        }
        let read = self.prefill_cached_with(tokens, start, start, &mut |_| between(term::reuse_progress()));
        self.adapt_every = adapt;
        if let (Some(cache), Some(still)) = (self.cache.as_mut(), still) {
            cache.still = still;
        }
        read.map(|_| ())
    }

    fn save(&mut self, file: &Path) -> Result<()> {
        self.save_slot(SLOT, file).map(|_| ())
    }

    fn restore(&mut self, start: &[u32], file: &Path) -> bool {
        let same = |tokens| tokens == start.len();
        if self.restore_slot(SLOT, file, OWNER).is_ok_and(same) {
            return true;
        }
        let _ = self.reset();
        false
    }

    /// The experts make room on the card, and get it back afterwards. A model without experts has nothing to
    /// move, so then the processor looks when the card is too full.
    fn look(&mut self, projector: &VisionProjector, on_card: bool, grid: (usize, usize), see: &dyn Fn() -> Result<Seen>) -> Result<Seen> {
        let need = projector.vram_bytes(grid.0, grid.1);
        if !on_card || self.cache.is_none() && !has_free(self, need) {
            return see();
        }
        self.with_picture_room(need, || {
            use_gpu(Some("cuda".to_owned()), 0, 0);
            let seen = see();
            // Another name closes what it opened on the card.
            use_gpu(None, 0, 0);
            seen
        })
    }

    fn drafts(&self) -> (usize, usize) {
        self.drafts
    }

    fn counts(&self) -> Counts {
        Counts { hits: self.hits, misses: self.misses, swaps: self.cache.as_ref().map_or(0, |cache| cache.swaps) }
    }

    fn expert_time(&self) -> Duration {
        self.cpu_time
    }

    fn observer(&mut self) -> Option<&mut ExpertObserver> {
        Some(&mut self.observer)
    }

    fn memory(&self) -> String {
        let (built, stash, parked) = self.host_memory();
        let mib = |bytes: usize| bytes as f64 / 1048576.0;
        format!("built {:.1} MiB, system-prompt stash {:.1} MiB, parked {:.1} MiB", mib(built), mib(stash), mib(parked))
    }

    fn kind(&self) -> &'static str {
        "card"
    }

    /// The experts that were used most are on the card from the next start on. It holds counts, no text.
    fn finish(&mut self) {
        if let Some(cache) = &self.cache {
            let _ = cache.save_profile();
        }
    }
}
