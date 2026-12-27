//! Added by AnviLLM: joins the symbols of one piece by the merge rules. The best pair always comes next: the lowest
//! rank, and the first of equal ones. A queue finds it, so a piece of n symbols takes about n steps and not n times n.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// No symbol, or none on that side.
const NONE: u32 = u32::MAX;

/// `rule` gives the rank of a pair and the symbol it becomes.
pub fn merge(symbols: &mut Vec<u32>, rule: impl Fn(u32, u32) -> Option<(u32, u32)>) {
    let end = symbols.len();
    let mut queue: BinaryHeap<_> = symbols
        .windows(2)
        .enumerate()
        .filter_map(|(at, pair)| rule(pair[0], pair[1]).map(|(rank, _)| Reverse((rank, at))))
        .collect();
    if queue.is_empty() {
        return;
    }
    // A joined symbol stays at the place of its left half; the right half becomes NONE.
    let mut next: Vec<usize> = (1..=end).collect();
    let mut before: Vec<usize> = (0..end).map(|at| at.wrapping_sub(1)).collect();
    while let Some(Reverse((rank, left))) = queue.pop() {
        let right = next[left];
        if symbols[left] == NONE || right == end {
            continue;
        }
        // The pair may be another one by now. That one has its own place in the queue.
        let Some((_, joined)) = rule(symbols[left], symbols[right]).filter(|now| now.0 == rank) else { continue };
        symbols[left] = joined;
        symbols[right] = NONE;
        let after = next[right];
        next[left] = after;
        if after < end {
            before[after] = left;
            queue.extend(rule(joined, symbols[after]).map(|(rank, _)| Reverse((rank, left))));
        }
        if left > 0 {
            let first = before[left];
            queue.extend(rule(symbols[first], joined).map(|(rank, _)| Reverse((rank, first))));
        }
    }
    symbols.retain(|&symbol| symbol != NONE);
}

#[cfg(test)]
mod tests {
    use super::merge;
    use std::collections::HashMap;

    /// Looks through the whole piece for every pair, as the rule says it.
    fn slowly(symbols: &mut Vec<u32>, rule: impl Fn(u32, u32) -> Option<(u32, u32)>) {
        loop {
            let pairs = symbols.windows(2).enumerate();
            let Some((_, at, joined)) = pairs.filter_map(|(at, pair)| rule(pair[0], pair[1]).map(|(rank, to)| (rank, at, to))).min() else { return };
            symbols[at] = joined;
            symbols.remove(at + 1);
        }
    }

    #[test]
    fn the_same_as_looking_through_everything() {
        let mut dice = 11_u64;
        let mut roll = |sides: u64| {
            dice ^= dice << 13;
            dice ^= dice >> 7;
            dice ^= dice << 17;
            dice % sides
        };
        for _ in 0..3_000 {
            // Few symbols and many rules, so that pairs overlap and the results join again.
            let count = 2 + roll(5) as u32;
            let mut rules = HashMap::new();
            for rank in 0..roll(30) as u32 {
                let pair = (roll(u64::from(count + rank)) as u32, roll(u64::from(count + rank)) as u32);
                rules.entry(pair).or_insert((rank, count + rank));
            }
            let rule = |a, b| rules.get(&(a, b)).copied();
            let start: Vec<u32> = (0..roll(60)).map(|_| roll(u64::from(count)) as u32).collect();
            let (mut quick, mut slow) = (start.clone(), start.clone());
            merge(&mut quick, rule);
            slowly(&mut slow, rule);
            assert_eq!(quick, slow, "{start:?} {rules:?}");
        }
    }

    #[test]
    fn a_very_long_word_is_no_problem() {
        let mut symbols = vec![0; 1 << 20];
        merge(&mut symbols, |a, b| (a == b && a < 20).then_some((a, a + 1)));
        assert_eq!(symbols, [20]);
    }
}
