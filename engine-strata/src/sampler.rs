//! How the next word is chosen.

use rusting_strata::ops::{seed, Sampler};
use rusting_strata::tokenizer::Tokenizer;

use crate::families::Family;
use crate::Config;

/// A new one for every answer: it remembers the answer's words for the penalty.
pub fn sampler(config: &Config, family: &dyn Family, tokenizer: &Tokenizer) -> Sampler {
    let tag = |text| tokenizer.token_id(text).map(|id| id as usize);
    Sampler {
        temp: config.temperature,
        top_k: config.top_k,
        top_p: config.top_p,
        // Today's engine cuts `top_p` on the shares before the temperature.
        top_p_before_temp: true,
        rng: seed(None),
        repeat: config.repeat_penalty,
        last_n: config.repeat_last_n,
        tool_tags: family.call_tags().and_then(|(open, close)| tag(open).zip(tag(close))),
        ..Sampler::greedy()
    }
}
