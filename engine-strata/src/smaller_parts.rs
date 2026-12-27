//! Room on a small card for a model without experts. All of it has to lie there, so the only thing that
//! can give way is how much of a prompt is read in one go. Smaller parts read slower and need less memory.

use anyhow::Result;

use crate::room::is_full;

const LEAST: usize = 256;

/// Tries again with half the `chunk` each time the card is too full. A model with experts has other ways
/// (`room.rs`), and gets one try here.
pub fn load<T>(chunk: usize, experts: bool, mut load: impl FnMut(usize) -> Result<T>) -> Result<T> {
    let mut chunk = chunk;
    loop {
        match load(chunk) {
            Err(problem) if !experts && chunk / 2 >= LEAST && is_full(&problem) => chunk /= 2,
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tried(experts: bool, fits: usize, problem: &'static str) -> (Vec<usize>, bool) {
        let mut tried = Vec::new();
        let result = load(2048, experts, |chunk| {
            tried.push(chunk);
            anyhow::ensure!(chunk <= fits, problem);
            Ok(())
        });
        (tried, result.is_ok())
    }

    #[test]
    fn reads_in_smaller_parts_on_a_full_card() {
        const FULL: &str = "CUDA_ERROR_OUT_OF_MEMORY";
        assert_eq!(tried(false, 4096, FULL), (vec![2048], true));
        assert_eq!(tried(false, 512, FULL), (vec![2048, 1024, 512], true));
        assert_eq!(tried(false, 0, FULL), (vec![2048, 1024, 512, 256], false));
        assert_eq!(tried(true, 512, FULL), (vec![2048], false), "its experts make room");
        assert_eq!(tried(false, 0, "the file is broken"), (vec![2048], false));
    }
}
