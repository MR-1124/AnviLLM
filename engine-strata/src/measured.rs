//! What a model needs on the graphics card besides its experts, where somebody has measured it.
//!
//! It can't be told from the file alone, and a number that is too small makes everything 5 to 10 times
//! slower. So only a model that is in [`ALL`] gets the largest room for its experts.
//! To add one: load it with a fixed `expert-room-mib`, read a long text, look at a picture, and take the
//! highest "dedicated" memory of the program minus the room.

use crate::{model_files, Config};

struct Measured {
    /// All parts of the file together. Another file of the same model has other weights.
    bytes: u64,
    /// It holds up to this context and chunk, with this type of K/V.
    context: usize,
    chunk: usize,
    cache_type: &'static str,
    /// Weights, state, K/V, prefill and working room, in MiB.
    rest: usize,
}

const ALL: &[Measured] = &[
    // Qwen4 35B-A3B Heretic v3 GSQ-RCO IQ3_XXS: at most 5913 MiB on the card, 2387 of them experts.
    Measured { bytes: 27_058_172_384, context: 32_768, chunk: 2_048, cache_type: "q8", rest: 3_526 },
];

/// In MiB. `None`: nobody has measured this model with these settings.
pub fn rest(config: &Config) -> Option<usize> {
    find(config, model_files::size(&config.model)?)
}

fn find(config: &Config, bytes: u64) -> Option<usize> {
    let fits = |one: &&Measured| {
        one.bytes == bytes
            && config.context <= one.context
            && config.chunk <= one.chunk
            && config.cache_type_k == one.cache_type
            && config.cache_type_v == one.cache_type
    };
    ALL.iter().find(fits).map(|one| one.rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_for_the_measured_model_and_settings() {
        // The two parts of the file as they lie on the laptop.
        let bytes = 15_537_914_144 + 11_520_258_240;
        let config = Config::default();
        assert_eq!(find(&config, bytes), Some(3_526));
        assert_eq!(find(&Config { context: 16_384, ..config.clone() }, bytes), Some(3_526));
        assert_eq!(find(&config, bytes + 1), None);
        assert_eq!(find(&Config { chunk: 4_096, ..config.clone() }, bytes), None);
        assert_eq!(find(&Config { context: 65_536, ..config.clone() }, bytes), None);
        assert_eq!(find(&Config { cache_type_k: "q5".to_owned(), ..config.clone() }, bytes), None);
        assert_eq!(rest(&config), None, "without a file");
    }
}
