//! The choice, replayed over recorded replies. Without a card. From RustyStrata, see `mod.rs`.

use super::policy::COLD;
use super::*;

/// Milliseconds measured on an RX 9070 XT with part of the experts on the CPU.
fn copy_ms(k: usize) -> f32 { 12.5 + 3.4 * k as f32 }
fn usual_ms(k: usize) -> f32 { [10.7, 13.3, 17.1][k] }

/// One position of a recorded reply. `head`: the draft head's guesses that were right there.
#[derive(Clone, Copy)]
struct Spot { head: usize, offered: usize, right: usize, matched: usize }

fn recorded() -> Vec<(String, Vec<Spot>)> {
    let text = include_str!("../../tests/fixtures/copy_rounds.txt");
    let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
    lines.chunks(2).map(|c| (c[0].to_string(), c[1].split(' ').map(|p| {
        let v: Vec<usize> = p.split(',').map(|x| x.parse().unwrap()).collect();
        let at = |i: usize| v.get(i).copied().unwrap_or(0);
        Spot { head: v[0], offered: at(1), right: at(2), matched: at(3) }
    }).collect())).collect()
}

/// Milliseconds for the reply with `depth` guesses of the head, and copies chosen by `policy`. A copy that is wrong
/// after its first token pays for its right tokens twice, as `copy_step.rs` does with one saved state.
fn replay(spots: &[Spot], depth: usize, mut policy: Option<&mut Policy>, slow: f32) -> f32 {
    let (mut i, mut ms) = (0, 0.0);
    if let Some(p) = policy.as_mut() { p.begin(); }
    while i < spots.len() {
        let s = spots[i];
        let take = policy.as_mut().map_or(0, |p| p.choose(s.offered, s.matched, depth));
        let copied = take > 0;
        let guessed = if copied { take } else { depth };
        let right = guessed.min(if copied { s.right } else { s.head });
        let again = if copied && right > 0 && right < take { copy_ms(right - 1) } else { 0.0 };
        let t = slow * if copied { copy_ms(take) + again } else { usual_ms(depth) };
        if let Some(p) = policy.as_mut() {
            let checked = s.offered.min(right + 1);
            p.observe(&Round { copied, guessed, right, ms: t }, s.matched, (checked, s.right.min(checked)), false);
        }
        i += right + 1;
        ms += t;
    }
    ms
}

fn repeats(name: &str) -> bool { name.starts_with("edit") || name.starts_with("quote") }

#[test]
fn recorded_replies_get_faster_and_none_clearly_slower() {
    let mut p = Policy::new();
    for (name, spots) in recorded() {
        let (a, b) = (replay(&spots, 1, None, 1.0), replay(&spots, 1, Some(&mut p), 1.0));
        println!("{name}: {:+.1}%", 100.0 * (a / b - 1.0));
        assert!(b < 1.04 * a, "{name}: {b} ms against {a} ms");
        if repeats(&name) { assert!(1.3 * b < a, "{name}: {b} ms against {a} ms"); }
    }
}

/// The first reply runs while the experts for its text are still on their way to the card.
#[test]
fn a_slow_first_reply_does_not_slow_the_next_ones() {
    for (name, spots) in recorded().iter().filter(|(name, _)| repeats(name)) {
        let mut p = Policy::new();
        replay(spots, 1, Some(&mut p), 1.7);
        let (a, b) = (replay(spots, 1, None, 1.0), replay(spots, 1, Some(&mut p), 1.0));
        assert!(1.25 * b < a, "{name}: {b} ms against {a} ms");
    }
}

#[test]
fn a_slower_computer_gets_the_same_choices() {
    for (_, spots) in recorded() {
        let (a, b) = (replay(&spots, 1, Some(&mut Policy::new()), 1.0), replay(&spots, 1, Some(&mut Policy::new()), 7.0));
        assert!((b / a / 7.0 - 1.0).abs() < 0.03, "{a} {b}");
    }
}

#[test]
fn copies_stop_when_their_measured_time_does_not_pay() {
    let mut p = Policy::new();
    assert!(p.choose(15, 40, 1) > 0);
    p.cold = 0;
    for _ in 0..2 { p.observe(&Round { copied: false, guessed: 1, right: 1, ms: 13.0 }, 0, (0, 0), false); }
    let slow = || Round { copied: true, guessed: 15, right: 15, ms: 400.0 };
    for _ in 0..200 { p.observe(&slow(), 40, (15, 15), false); }
    let mut chosen = 0;
    for _ in 0..1000 {
        if p.choose(15, 40, 1) == 0 { continue; }
        chosen += 1;
        p.observe(&slow(), 40, (15, 15), false);
    }
    assert!((1..=10).contains(&chosen), "only rare retries: {chosen}");
}

#[test]
fn a_slow_moment_does_not_end_copies() {
    let mut p = Policy::new();
    p.cold = 0;
    let (mut copies, mut late, mut elapsed) = (0, 0, 0.0);
    for i in 0..2000 {
        if i % 150 == 0 { p.begin(); }
        let k = p.choose(15, 40, 1);
        // Another program holds the card for the first five seconds.
        let ms = if k == 0 { 13.0 } else if elapsed < 5000.0 { 400.0 } else { copy_ms(k) };
        elapsed += ms;
        copies += usize::from(k > 0);
        late += usize::from(k > 0 && i >= 1000);
        let round = if k == 0 { Round { copied: false, guessed: 1, right: 1, ms } } else { Round { copied: true, guessed: k, right: k, ms } };
        p.observe(&round, 40, (k.max(2), k.max(2)), false);
    }
    assert!(late > 900, "{late} of 1000 ({copies} in all)");
}

#[test]
fn an_unused_copy_that_was_right_is_learned() {
    let mut p = Policy::new();
    assert_eq!(p.choose(15, 5, 1), 0);
    for _ in 0..40 { p.observe(&Round { copied: false, guessed: 1, right: 1, ms: 13.0 }, 5, (2, 2), false); }
    assert!(p.choose(15, 5, 1) >= 7);
}

#[test]
fn cold_and_catch_up_rounds_teach_no_cost() {
    let mut p = Policy::new();
    let plain = |ms| Round { copied: false, guessed: 0, right: 0, ms };
    for _ in 0..COLD { p.observe(&plain(90.0), 0, (0, 0), false); }
    p.observe(&plain(90.0), 0, (0, 0), true);
    p.observe(&plain(900.0), 0, (0, 0), false);
    assert_eq!(p.costs.usual(0), 1.0, "nothing learned yet");
    p.observe(&plain(10.0), 0, (0, 0), false);
    assert_eq!(p.costs.usual(0), 10.0);
    p.begin();
    assert_eq!((p.costs.usual(0), p.cold), (10.0, COLD));
}

#[test]
fn a_copy_ends_at_the_end_of_a_reply_and_before_a_picture() {
    let mut c = CopyGuesses::new(vec![99], 100);
    c.for_reply(&[1, 2, 3, 4, 5, 99, 6, 7, 1, 2, 3]);
    assert_eq!(c.offer(4, 16, 1).tokens, [5, 99]);
    assert_eq!(c.offer(4, 1, 1).tokens, [5]);
    c.for_reply(&[1, 2, 3, 4, 5, 100_001, 6, 7, 1, 2, 3]);
    assert_eq!(c.offer(4, 16, 1).tokens, [5]);
}

#[test]
fn a_choice_takes_microseconds_in_a_full_chat() {
    let mut c = CopyGuesses::new(vec![], 100);
    // The worst case: every run is a match, so the search always walks its full length.
    c.for_reply(&vec![5; 256 * 1024]);
    let t = std::time::Instant::now();
    for _ in 0..1000 { std::hint::black_box(c.offer(5, 16, 1)); }
    let us = t.elapsed().as_micros() / 1000;
    assert!(us < 200, "{us} us");
}
