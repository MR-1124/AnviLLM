//! Which graphics cards the engine runs on. Asked before a download of many GB, not after it.

/// The card's compute capability, NVIDIA's number for its generation: 6.1 is GTX 10, 7.5 is GTX 16 and RTX 20.
pub type Level = (i32, i32);

const FIRST: Level = (6, 1);
/// Volta, a few workstation cards. NVIDIA's compiler dropped it, and AnviLLM brings no finished code for it.
const WITHOUT_CODE: Level = (7, 0);

/// A card whose level isn't known may be tried.
pub fn works(level: Option<Level>) -> bool {
    level.is_none_or(|level| level >= FIRST && level != WITHOUT_CODE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_gtx_10_on() {
        for level in [(6, 1), (7, 5), (8, 6), (8, 9), (12, 0)] {
            assert!(works(Some(level)), "{level:?}");
        }
        assert!(works(None));
        for level in [(5, 2), (6, 0), (7, 0)] {
            assert!(!works(Some(level)), "{level:?}");
        }
    }
}
