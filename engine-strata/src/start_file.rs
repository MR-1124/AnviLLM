//! The start text as the model has read it, kept for the next start of the program.

use std::path::Path;

use anyhow::Result;
use rusting_strata::gpu_model::GpuModel;

/// The one chat that this engine has at a time.
const SLOT: usize = 0;
const OWNER: u64 = 0;

/// Reads the start text and saves it. `stopped` ends it between two chunks. `true` when it is saved;
/// without that (a full drive) the text is only read again next time.
///
/// The start text is the same for every chat; it must leave the experts' routing counts and
/// placement as they were, or a start that read it and one that restored it would place different
/// experts (and round differently). So the cache is held still during this read. The caller
/// restores this file before a prompt that cannot continue the state in the GPU (`starts.rs`),
/// so no host copy of the start state is kept.
pub fn read_and_save(gpu: &mut GpuModel<'_>, start: &[u32], next: u32, file: Option<&Path>, stopped: &dyn Fn() -> bool) -> Result<bool> {
    let _awake = crate::power::awake();
    // Something has to come after the part that is kept.
    let mut tokens = start.to_vec();
    tokens.push(next);
    let adapt = gpu.adapt_every;
    gpu.adapt_every = 0;
    let still = gpu.cache.as_ref().map(|cache| cache.still);
    if let Some(cache) = gpu.cache.as_mut() {
        cache.still = true;
    }
    let read = gpu.prefill_cached_with(&tokens, start.len(), start.len(), &mut |_| {
        anyhow::ensure!(!stopped(), "stopped");
        Ok(())
    });
    gpu.adapt_every = adapt;
    if let (Some(cache), Some(still)) = (gpu.cache.as_mut(), still) {
        cache.still = still;
    }
    read?;
    Ok(file.is_some_and(|file| gpu.save_slot(SLOT, file).is_ok()))
}

/// `false`: there is none that fits, so the text has to be read. The caller has compared the key.
pub fn restore(gpu: &mut GpuModel<'_>, start: &[u32], file: &Path) -> bool {
    let same = |tokens| tokens == start.len();
    if gpu.restore_slot(SLOT, file, OWNER).is_ok_and(same) {
        return true;
    }
    let _ = gpu.reset();
    false
}
