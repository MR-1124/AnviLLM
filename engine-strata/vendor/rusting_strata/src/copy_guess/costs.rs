//! What each kind of step costs on this computer, learned while it runs. From RustyStrata, see `mod.rs`.

/// Tokens that one step may copy. Few, because each has to learn its cost.
pub(super) const SIZES: [usize; 3] = [3, 7, 15];
const MOST: usize = SIZES[2];

/// Weight of a new time in a cost average. One round counts at most three times the average.
const RATE: f32 = 0.1;
/// How far a copy's learned cost moves back to the guess each time it is the only reason to refuse the copy. A cost
/// learned in a slow moment, such as a first reply whose experts are still moving to the card, then gets measured again.
/// The step halves each time that measurement confirms the cost, down to the second number,
/// and doubles with each new reply.
const FORGET: (f32, f32) = (0.1, 0.002);

/// Before any was measured: a step as a multiple of one without guesses. Each token more to check needs its own experts.
fn copy_shape(k: usize) -> f32 { 1.18 + 0.32 * k as f32 }
fn usual_shape(k: usize) -> f32 { 1.0 + 0.27 * k as f32 }

/// Milliseconds per kind of step. Until one has run, the shape measured on one card scales a known one.
pub(super) struct Costs {
    usual: [Option<f32>; MOST + 1],
    copy: [Option<f32>; SIZES.len()],
    stale: bool,
    forget: f32,
    ran: [[bool; MOST + 1]; 2],
}

fn learn(avg: &mut Option<f32>, ms: f32) {
    // Other programs only ever make a round slower, so a much faster one means the average is out of date.
    *avg = Some(avg.map_or(ms, |a| if ms < 0.7 * a { ms } else { a + RATE * (ms.min(3.0 * a) - a) }));
}

impl Costs {
    pub(super) fn new() -> Self {
        Self { usual: [None; MOST + 1], copy: [None; SIZES.len()], stale: false, forget: FORGET.0, ran: [[false; MOST + 1]; 2] }
    }

    /// The costs belong to the computer and stay; only a refused copy may be tried again sooner.
    pub(super) fn new_reply(&mut self) { self.forget = (self.forget * 2.0).min(FORGET.0); }

    pub(super) fn usual(&self, k: usize) -> f32 {
        let k = k.min(MOST);
        if let Some(ms) = self.usual[k] { return ms; }
        let near = (0..=MOST).filter(|&i| self.usual[i].is_some()).min_by_key(|&i| i.abs_diff(k));
        near.map_or(1.0, |i| self.usual[i].unwrap() / usual_shape(i)) * usual_shape(k)
    }

    /// `SIZES[i]` tokens copied, before any was measured.
    pub(super) fn copy_guess(&self, i: usize, depth: usize) -> f32 {
        self.usual(depth) / usual_shape(depth) * copy_shape(SIZES[i])
    }

    pub(super) fn copy(&self, i: usize, depth: usize) -> f32 {
        let near = (0..SIZES.len()).filter(|&j| self.copy[j].is_some()).min_by_key(|&j| j.abs_diff(i));
        near.map_or_else(|| self.copy_guess(i, depth), |j| self.copy[j].unwrap() / copy_shape(SIZES[j]) * copy_shape(SIZES[i]))
    }

    pub(super) fn learn(&mut self, copied: bool, k: usize, ms: f32) {
        // The first round of a size may include building something for it.
        if !std::mem::replace(&mut self.ran[usize::from(copied)][k.min(MOST)], true) { return; }
        if !copied { return learn(&mut self.usual[k.min(MOST)], ms); }
        let Some(i) = SIZES.iter().position(|&size| size == k) else { return };
        if std::mem::take(&mut self.stale) {
            (self.copy, self.forget) = ([None; SIZES.len()], (self.forget / 2.0).max(FORGET.1));
        } else {
            self.forget = FORGET.0;
        }
        learn(&mut self.copy[i], ms);
    }

    pub(super) fn forget(&mut self, depth: usize) {
        for i in 0..SIZES.len() {
            let guess = self.copy_guess(i, depth);
            if let Some(ms) = self.copy[i].as_mut().filter(|ms| **ms > guess) { *ms += self.forget * (guess - *ms); }
        }
        self.stale = true;
    }
}
