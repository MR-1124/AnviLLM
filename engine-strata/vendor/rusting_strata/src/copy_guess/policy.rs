//! The choice, without tokens or a card, so recorded rounds can be replayed through it. From RustyStrata, see `mod.rs`.

use super::costs::{Costs, SIZES};

/// A copy must promise this much more than the usual step.
const MARGIN: f32 = 1.1;
/// Memory of the shares of right guesses, per observation.
const COPY_DECAY: f32 = 0.9;
const USUAL_DECAY: f32 = 0.95;
/// Rounds at the start of a reply whose times are not learned: the experts of the last reply are still on the card.
pub(super) const COLD: u32 = 4;
const DEPTHS: usize = SIZES[SIZES.len() - 1];

/// A decaying share of hits.
#[derive(Clone, Copy)]
struct Share { hits: f32, tries: f32 }

impl Share {
    const fn new(share: f32, weight: f32) -> Self { Self { hits: share * weight, tries: weight } }
    fn get(self) -> f32 { (self.hits / self.tries).min(0.99) }
    fn add(&mut self, decay: f32, hits: usize, tries: usize) {
        self.hits = self.hits * decay + hits as f32;
        self.tries = self.tries * decay + tries as f32;
    }
}

/// How often the first copied token is right, and each one after it, by the length of the match (4, 8, 16, 32 up).
const COPY_START: [[Share; 2]; 4] = [
    [Share::new(0.25, 3.0), Share::new(0.6, 3.0)],
    [Share::new(0.3, 3.0), Share::new(0.75, 3.0)],
    [Share::new(0.5, 3.0), Share::new(0.85, 3.0)],
    [Share::new(0.9, 3.0), Share::new(0.97, 3.0)],
];
const USUAL_START: [Share; DEPTHS] = [Share::new(0.8, 2.0); DEPTHS];

fn by_match(matched: usize) -> usize {
    match matched { 0..8 => 0, 8..16 => 1, 16..32 => 2, _ => 3 }
}

/// What a step did.
pub(super) struct Round { pub copied: bool, pub guessed: usize, pub right: usize, pub ms: f32 }

pub(super) struct Policy {
    pub(super) costs: Costs,
    copy: [[Share; 2]; 4],
    /// How often the usual step's guess `i` is right when the ones before it were.
    usual: [Share; DEPTHS],
    pub(super) cold: u32,
}

impl Policy {
    pub(super) fn new() -> Self { Self { costs: Costs::new(), copy: COPY_START, usual: USUAL_START, cold: COLD } }

    /// What is right depends on the text, so each reply starts over.
    pub(super) fn begin(&mut self) {
        (self.copy, self.usual, self.cold) = (COPY_START, USUAL_START, COLD);
        self.costs.new_reply();
    }

    /// Tokens that a usual step with `depth` guesses is expected to give.
    fn expected(&self, depth: usize) -> f32 {
        let (mut tokens, mut all) = (1.0, 1.0);
        for s in &self.usual[..depth] { all *= s.get(); tokens += all; }
        tokens
    }

    /// Tokens to copy of `offered` whose context matched `matched` tokens, or 0 for the usual step of `depth` guesses.
    pub(super) fn choose(&mut self, offered: usize, matched: usize, depth: usize) -> usize {
        let depth = depth.min(DEPTHS);
        let least = MARGIN * self.expected(depth) / self.costs.usual(depth);
        let [first, rest] = self.copy[by_match(matched)].map(Share::get);
        let best = |cost: &dyn Fn(usize) -> f32| {
            SIZES.iter().enumerate().filter(|&(_, &k)| k <= offered)
                .map(|(i, &k)| (k, (1.0 + first * (1.0 - rest.powi(k as i32)) / (1.0 - rest)) / cost(i)))
                .filter(|&(_, rate)| rate > least).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |(k, _)| k)
        };
        let k = best(&|i| self.costs.copy(i, depth));
        if k == 0 && best(&|i| self.costs.copy_guess(i, depth)) > 0 { self.costs.forget(depth); }
        k
    }

    /// `seen`: of the copy on offer, whether or not it was used, the tokens that can be checked against the reply now
    /// and how many of them are right. `catch_up`: the step also did work a round before it left behind.
    pub(super) fn observe(&mut self, r: &Round, matched: usize, seen: (usize, usize), catch_up: bool) {
        if self.cold > 0 { self.cold -= 1; }
        else if r.copied || !catch_up { self.costs.learn(r.copied, r.guessed, r.ms); }
        if !r.copied {
            for i in 0..r.guessed.min(DEPTHS).min(r.right + 1) { self.usual[i].add(USUAL_DECAY, usize::from(i < r.right), 1); }
        }
        let (checked, right) = seen;
        if checked > 0 {
            let [first, rest] = &mut self.copy[by_match(matched)];
            first.add(COPY_DECAY, usize::from(right > 0), 1);
            if right > 0 { rest.add(COPY_DECAY, right - 1, right - 1 + usize::from(right < checked)); }
        }
    }
}
