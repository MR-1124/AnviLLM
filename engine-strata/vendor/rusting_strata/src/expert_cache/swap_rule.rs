//! Added by AnviLLM: when a missed expert takes the place of one on the card. `STRATA_SWAP_RULE` is
//! "every keep ratio plus": every so many tokens the counts shrink to `keep`, and an expert moves in when its count is
//! at least `ratio` times that of the coldest one, and `plus`. Unset: "8 0.95 1.5 2", as before.

use std::sync::LazyLock;

pub struct SwapRule { every: f32, pub keep: f32, pub ratio: f32, pub plus: f32 }

pub static RULE: LazyLock<SwapRule> = LazyLock::new(|| std::env::var("STRATA_SWAP_RULE").ok().and_then(|text| SwapRule::read(&text)).unwrap_or(USUAL));
const USUAL: SwapRule = SwapRule { every: 8.0, keep: 0.95, ratio: 1.5, plus: 2.0 };

impl SwapRule {
    fn read(text: &str) -> Option<SwapRule> {
        let mut numbers = text.split_whitespace().map_while(|n| n.parse::<f32>().ok());
        let rule = SwapRule { every: numbers.next()?, keep: numbers.next()?, ratio: numbers.next()?, plus: numbers.next()? };
        (rule.every >= 1.0 && rule.keep > 0.0 && rule.keep < 1.0).then_some(rule)
    }

    /// The share of the long counts (the saved profile) that stays: they fade equally fast per token with any rule.
    pub fn long_keep(&self) -> f32 { if self.every == 8.0 { 0.999 } else { 0.999f32.powf(self.every / 8.0) } }

    /// What a layer's counts add up to after a while, with `used` experts per token.
    pub fn steady(&self, used: usize) -> f32 { used as f32 * self.every / (1.0 - self.keep) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_rule_is_the_old_one_and_nonsense_is_refused() {
        assert_eq!(USUAL.steady(8), (8 * 8) as f32 / (1.0 - 0.95));
        assert_eq!(USUAL.long_keep(), 0.999);
        let quick = SwapRule::read("2 0.93 1.5 2").unwrap();
        assert!((quick.long_keep().powi(4) - 0.999).abs() < 1e-6);
        for text in ["", "2 0.9 1.5", "0 0.9 1 1", "2 1 1 1", "a b c d"] { assert!(SwapRule::read(text).is_none()); }
    }
}
