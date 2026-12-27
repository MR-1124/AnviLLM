//! For a piece that is not in the file: what the file has instead, so that the model can copy it at
//! once. Told only to read again, it makes the same mistake again.

use std::collections::HashMap;

use super::plain;
use crate::tools::real::look::shorten;

const MOST_LINES: usize = 40;
const MOST_LETTERS: usize = 3_000;
const LONGEST_LINE: usize = 1_000;
/// In the line that says what differs.
const LONGEST_PART: usize = 200;
/// Lines after the piece, in case one was left out.
const AFTER: usize = 2;

pub fn explain(text: &str, old: &str) -> String {
    if is_numbered(old) {
        return "old_string has the line numbers of read_file in it. Leave them out.".to_owned();
    }
    let lines: Vec<_> = text.lines().collect();
    let old: Vec<_> = old.lines().skip_while(|line| line.trim().is_empty()).collect();
    let Some(start) = nearest(&lines, &old) else {
        return "old_string is not in the file, and nothing in it is close. Find the place with search_file."
            .to_owned();
    };
    // What the lines say comes before how they are spaced.
    let differs = |same: &dyn Fn(&str, &str) -> bool| {
        (0..old.len()).find(|&n| !lines.get(start + n).is_some_and(|line| same(line, old[n])))
    };
    let other = differs(&|a, b| plain(a) == plain(b)).or_else(|| differs(&|a, b| a == b)).unwrap_or(0);

    let from = if other < MOST_LINES { start } else { start + other - MOST_LINES / 4 };
    let from = from.min(lines.len() - 1);
    let to = (start + old.len() + AFTER).min(from + MOST_LINES).min(lines.len());
    let mut shown = String::new();
    let mut last = from;
    for line in &lines[from..to] {
        let line = shorten(line, LONGEST_LINE);
        if !shown.is_empty() && shown.len() + line.len() > MOST_LETTERS {
            break;
        }
        shown.push_str(&line);
        shown.push('\n');
        last += 1;
    }
    let part = |line: &str| shorten(line, LONGEST_PART);
    let theirs = lines.get(start + other).map_or("(the file has ended)".to_owned(), |line| part(line));
    format!(
        "old_string is not in the file, nothing was changed. The closest place differs first at line {}:\n\
         file:       {theirs}\n\
         old_string: {}\n\
         Copy old_string from these lines of the file, only as many as you need. Lines {} to {last}:\n{}",
        start + other + 1,
        part(old[other]),
        from + 1,
        shown.trim_end_matches('\n'),
    )
}

/// The line where the piece would begin if it were there, from 0.
fn nearest(lines: &[&str], old: &[&str]) -> Option<usize> {
    let mut places: HashMap<String, Vec<usize>> = HashMap::new();
    for (n, line) in old.iter().enumerate().filter(|(_, line)| !line.trim().is_empty()) {
        places.entry(plain(line)).or_default().push(n);
    }
    // Every line that both have speaks for a start, and a long one says more than a bracket.
    let mut votes: HashMap<usize, usize> = HashMap::new();
    for (at, line) in lines.iter().enumerate() {
        let line = plain(line);
        for n in places.get(&line).into_iter().flatten().filter(|n| **n <= at) {
            *votes.entry(at - n).or_default() += line.len();
        }
    }
    let best = votes.into_iter().max_by_key(|&(start, votes)| (votes, std::cmp::Reverse(start)));
    // Only brackets in common is nothing in common.
    let enough = old.iter().map(|line| plain(line).len()).sum::<usize>() / 5;
    best.filter(|(_, votes)| *votes > enough.max(3)).map(|(start, _)| start).or_else(|| most_words(lines, old))
}

/// No line is the same: the one that has most words of the longest line of the piece.
fn most_words(lines: &[&str], old: &[&str]) -> Option<usize> {
    let words = |line: &str| -> Vec<String> {
        line.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_owned).collect()
    };
    let (n, longest) = old.iter().enumerate().max_by_key(|(_, line)| line.trim().len())?;
    let looked_for = words(longest);
    let shared = |line: &str| {
        let mut there = words(line);
        let found = looked_for.iter().filter(|word| {
            let at = there.iter().position(|other| other == *word);
            at.map(|at| there.swap_remove(at)).is_some()
        });
        (found.count(), std::cmp::Reverse(there.len()))
    };
    let scored = lines.iter().enumerate().skip(n).map(|(at, line)| (shared(line), at));
    let ((found, _), at) = scored.max_by_key(|&(shared, at)| (shared, std::cmp::Reverse(at)))?;
    (found > 0 && found * 5 >= looked_for.len() * 3).then(|| at - n)
}

/// `316  const x`, `317  const y`: copied with the numbers that `read_file` puts before each line.
fn is_numbered(old: &str) -> bool {
    let number = |line: &str| {
        let line = line.trim_start();
        let digits = line.find(|c: char| !c.is_ascii_digit()).unwrap_or(line.len());
        let after = &line[digits..];
        (after.is_empty() || after.starts_with("  ")).then(|| line[..digits].parse::<usize>().ok()).flatten()
    };
    let numbers: Option<Vec<_>> = old.trim_matches('\n').lines().map(number).collect();
    numbers.is_some_and(|numbers| numbers.windows(2).all(|two| two[1] == two[0] + 1))
}
