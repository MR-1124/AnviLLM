//! Guesses copied from the chat: when the end of the reply already stands earlier in the chat, what followed it there
//! is offered as the next tokens. Before each step this picks between such a copy and the usual step (the draft head's
//! guess), by expected tokens per measured millisecond. So copies end by themselves where they don't pay.
//!
//! Added by AnviLLM, taken from RustyStrata (<https://github.com/codename-zen/RustyStrata>, `src/draft_policy.rs`,
//! commits b18951cf and fc09c150, RustingStrata License). The idea of weighing guesses by their measured cost is from
//! `adaptive_k.zig` of NeuralSplice (<https://github.com/joshuaswarren/neuralsplice>, Apache-2.0). Changed here: only the
//! part for copies, in three files, other sizes, and a count for the tests. No guess is taken without the
//! model's check (`gpu_model/copy_step.rs`).

mod costs;
mod index;
mod policy;
#[cfg(test)]
mod tests;

use index::Index;
use policy::{Policy, Round};

/// The most tokens in one copy: with the token before them they fill four groups of four, as the kernels take them.
const MOST: usize = costs::SIZES[costs::SIZES.len() - 1];

/// The copy on offer for one step.
pub(crate) struct Offer { tokens: Vec<u32>, matched: usize, take: usize }

impl Offer {
    /// The tokens to check, empty for the usual step.
    pub(crate) fn guess(&self) -> &[u32] { &self.tokens[..self.take] }
}

/// What the copies did, for measurements.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Copied {
    pub steps: usize,
    pub guessed: usize,
    pub right: usize,
}

/// The copies for one model: the chat to copy from, and the choice.
pub struct CopyGuesses { index: Index, policy: Policy, ends: Vec<u32>, words: usize, pub copied: Copied }

impl CopyGuesses {
    /// `ends`: tokens that end a reply; a copy goes no further. `words`: how many tokens the model knows; the numbers
    /// above stand for pictures and are never copied.
    pub fn new(ends: Vec<u32>, words: usize) -> Self {
        Self { index: Index::new(), policy: Policy::new(), ends, words, copied: Copied::default() }
    }

    /// A reply to `prompt` starts.
    pub fn for_reply(&mut self, prompt: &[u32]) -> &mut Self {
        self.index.set(prompt);
        self.policy.begin();
        self
    }

    /// `tokens` entered the chat without a choice.
    pub fn push(&mut self, tokens: &[u32]) { for &t in tokens { self.index.push(t); } }

    /// Choose the step that feeds `next`: a copy of at most `room` tokens, or the usual step with `depth` guesses.
    pub(crate) fn offer(&mut self, next: u32, room: usize, depth: usize) -> Offer {
        let Some((at, matched)) = self.index.find(next) else { return Offer { tokens: vec![], matched: 0, take: 0 } };
        let from = &self.index.tokens()[at..];
        let most = &from[..from.len().min(room).min(MOST)];
        let most = &most[..most.iter().position(|&t| t as usize >= self.words).unwrap_or(most.len())];
        let tokens = most[..most.iter().position(|t| self.ends.contains(t)).map_or(most.len(), |i| i + 1)].to_vec();
        let take = self.policy.choose(tokens.len(), matched, depth);
        Offer { tokens, matched, take }
    }

    /// The step after `offer` fed `fed` (the token and its right guesses, of `guessed`) and picked `next`.
    /// `catch_up`: the step also did work that a copy before it left behind.
    pub(crate) fn observe(&mut self, offer: &Offer, fed: &[u32], next: u32, guessed: usize, ms: f32, catch_up: bool) {
        let copied = offer.take > 0;
        let right = offer.tokens.iter().zip(fed[1..].iter().chain([&next])).take_while(|(a, b)| a == b).count();
        let seen = (offer.tokens.len().min(fed.len()), right);
        self.policy.observe(&Round { copied, guessed, right: fed.len() - 1, ms }, offer.matched, seen, catch_up);
        if copied {
            self.copied.steps += 1;
            self.copied.guessed += guessed;
            self.copied.right += fed.len() - 1;
        }
        self.push(fed);
    }
}
