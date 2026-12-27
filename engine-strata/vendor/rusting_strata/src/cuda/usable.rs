//! Added by AnviLLM, not part of the original RustingStrata.

use cudarc::driver::CudaContext;

/// Whether there is a card that this engine can run on, without building or loading its kernels.
pub fn usable(device: usize) -> bool {
    // SAFETY: only looks for the driver's library.
    if !unsafe { cudarc::driver::sys::is_culib_present() } {
        return false;
    }
    let level = CudaContext::new(device).and_then(|card| card.compute_capability());
    level.is_ok_and(|level| super::min_arch_error("", level).is_none())
}
