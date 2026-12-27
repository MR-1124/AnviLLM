//! How much of each message the model reads.

use super::REMOVED;
use crate::transcript::Message;

/// Results shorter than this stay, because the note in their place is not much shorter.
const SHORT: usize = 300;

/// Results that are worth removing.
pub fn is_long(result: &str) -> bool {
    result.len() > SHORT
}

pub fn long_results(message: &Message) -> usize {
    let results = message.tools.iter().map(|activity| activity.result.len());
    results.filter(|&length| length > SHORT).sum()
}

/// Letters that the model reads of a message.
pub struct Parts {
    pub text: usize,
    pub files: usize,
    pub thoughts: usize,
    pub results: usize,
}

pub fn letters(message: &Message) -> usize {
    let Parts { text, files, thoughts, results } = parts(message);
    text + files + thoughts + results
}

pub fn parts(message: &Message) -> Parts {
    let results: usize = message
        .tools
        .iter()
        .map(|activity| match message.hidden.results && is_long(&activity.result) {
            true => REMOVED.len(),
            false => activity.result.len(),
        })
        .sum();
    let thoughts = if message.hidden.thoughts { 0 } else { message.thinking.len() };
    let files: usize = message.files.iter().map(|file| file.text.len()).sum();
    let check = message.check.as_ref().map_or(0, |check| check.for_model.len());
    Parts { text: message.source.len().max(message.text.len()), files, thoughts, results: results + check }
}
