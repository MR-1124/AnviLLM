//! Pinned staging ring size for host-to-device copies on CUDA.
//!
//! The ring is a window of in-flight DMAs: a copy is staged into it and queued, and the host fills
//! the next one while the card reads the last. 64 MiB by default; `STRATA_RING_MIB` sets another
//! size in whole MiB (at least 1), and larger copies are still split at the ring's size.

use std::sync::OnceLock;

const DEFAULT_MIB: usize = 64;
const MIN_MIB: usize = 1;

/// Ring bytes.
pub fn bytes() -> usize {
    static BYTES: OnceLock<usize> = OnceLock::new();
    *BYTES.get_or_init(|| {
        let mib = std::env::var("STRATA_RING_MIB")
            .ok()
            .and_then(|value| value.trim().parse::<usize>().ok())
            .map_or(DEFAULT_MIB, |mib| mib.max(MIN_MIB));
        mib << 20
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_is_whole_mib() {
        assert!(bytes() >= MIN_MIB << 20);
        assert_eq!(bytes() % (1 << 20), 0);
    }
}
