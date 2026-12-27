//! Reads what is new of a prompt.

use std::time::{Duration, Instant};

use anyhow::{bail, Result};
use rusting_strata::gpu_model::GpuModel;
use rusting_strata::term;

use crate::prompt::Prompt;

pub struct Read {
    /// One number for each word of the model: how well it fits next.
    pub logits: Vec<f32>,
    /// Tokens that were really read, without those it still knew.
    pub new: usize,
    pub time: Duration,
}

/// `progress` gets the tokens read and the tokens to read. `None` when it was stopped.
pub fn read(
    gpu: &mut GpuModel<'_>,
    prompt: &Prompt,
    stopped: &dyn Fn() -> bool,
    progress: &dyn Fn(usize, usize),
) -> Result<Option<Read>> {
    run(gpu, prompt.tokens.len(), stopped, progress, |gpu, between| {
        gpu.prefill_cached_with(&prompt.tokens, prompt.start, prompt.history, between)
    })
}

type Between<'b, 'm> = &'b mut dyn FnMut(&mut GpuModel<'m>) -> Result<()>;

/// `prefill` gives the numbers for the next word and the tokens that it still knew.
pub(crate) fn run<'m>(
    gpu: &mut GpuModel<'m>,
    total: usize,
    stopped: &dyn Fn() -> bool,
    progress: &dyn Fn(usize, usize),
    prefill: impl FnOnce(&mut GpuModel<'m>, Between<'_, 'm>) -> Result<(Vec<f32>, usize)>,
) -> Result<Option<Read>> {
    let _awake = crate::power::awake();
    let begin = Instant::now();
    // It is asked between two chunks only.
    let mut between = |_: &mut GpuModel<'m>| {
        if let Some((known, done)) = term::reuse_progress() {
            progress(done, total.saturating_sub(known));
        }
        if stopped() {
            bail!("stopped");
        }
        Ok(())
    };
    term::reuse_reset();
    progress(0, total);
    match prefill(gpu, &mut between) {
        Ok((logits, known)) => {
            progress(total - known, total - known);
            let time = begin.elapsed();
            if std::env::var_os("ANVILLM_DEBUG_TIMING").is_some() {
                eprintln!("[read] {total} tokens, {known} known, {} new, {:.2} s", total - known, time.as_secs_f64());
            }
            Ok(Some(Read { logits, new: total - known, time }))
        }
        Err(_) if stopped() => Ok(None),
        Err(problem) => Err(problem),
    }
}
