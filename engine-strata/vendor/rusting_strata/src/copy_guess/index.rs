//! The chat and where each run of four tokens occurs in it. From RustyStrata, see `mod.rs`.

const MIN_MATCH: usize = 4;
const MAX_MATCH: usize = 64;
/// Earlier places with the same last four tokens that one search compares.
const WALK: usize = 16;
const HEADS: usize = 1 << 16;
const NONE: u32 = u32::MAX;

pub(super) struct Index { tokens: Vec<u32>, heads: Vec<u32>, prev: Vec<u32> }

fn slot(run: &[u32]) -> usize {
    let h = run.iter().fold(0u32, |h, &t| (h ^ t).wrapping_mul(0x9E37_79B1).rotate_left(15));
    h as usize & (HEADS - 1)
}

impl Index {
    pub(super) fn new() -> Self { Self { tokens: vec![], heads: vec![NONE; HEADS], prev: vec![] } }

    pub(super) fn tokens(&self) -> &[u32] { &self.tokens }

    pub(super) fn push(&mut self, t: u32) {
        self.tokens.push(t);
        let Some(at) = self.tokens.len().checked_sub(MIN_MATCH) else { return };
        let s = slot(&self.tokens[at..]);
        self.prev.push(std::mem::replace(&mut self.heads[s], at as u32));
    }

    fn truncate(&mut self, n: usize) {
        while self.tokens.len() > n {
            if let Some(before) = self.prev.pop() {
                let s = slot(&self.tokens[self.prev.len()..][..MIN_MATCH]);
                self.heads[s] = before;
            }
            self.tokens.pop();
        }
    }

    /// Goes to this chat. What it has in common with the one before is kept.
    pub(super) fn set(&mut self, tokens: &[u32]) {
        let same = self.tokens.iter().zip(tokens).take_while(|(a, b)| a == b).count();
        self.truncate(same);
        for &t in &tokens[same..] { self.push(t); }
    }

    /// The longest earlier match of the chat's end plus `next`: where its continuation starts, and its length.
    pub(super) fn find(&self, next: u32) -> Option<(usize, usize)> {
        let h = &self.tokens;
        let end = h.len();
        if end < MIN_MATCH { return None; }
        let key = [h[end - 3], h[end - 2], h[end - 1], next];
        let (mut at, mut best) = (self.heads[slot(&key)], None);
        for _ in 0..WALK {
            if at == NONE { break; }
            let last = at as usize + MIN_MATCH - 1;
            if h[last] == next {
                let n = 1 + (1..MAX_MATCH.min(last + 1)).take_while(|&i| h[last - i] == h[end - i]).count();
                if n >= MIN_MATCH && best.is_none_or(|(_, b)| n > b) { best = Some((last + 1, n)); }
                if n == MAX_MATCH { break; }
            }
            at = self.prev[at as usize];
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_chat_finds_what_a_new_index_finds() {
        let mut rng = 7u32;
        let mut text = |n: usize| (0..n).map(|_| { rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); rng >> 30 }).collect::<Vec<u32>>();
        let mut kept = Index::new();
        for n in [300, 40, 500, 3, 0, 200] {
            let mut t = kept.tokens[..kept.tokens.len() / 2].to_vec();
            t.extend(text(n));
            kept.set(&t);
            let mut new = Index::new();
            new.set(&t);
            for next in 0..4 { assert_eq!(kept.find(next), new.find(next)); }
        }
    }

    #[test]
    fn the_longest_match_wins() {
        let mut index = Index::new();
        index.set(&[1, 2, 3, 4, 5, 6, 7, 8, 50, 51, 9, 9, 5, 6, 7, 8, 60, 61, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(index.find(8), Some((8, 8)));
        assert_eq!(index.find(77), None);
    }
}
