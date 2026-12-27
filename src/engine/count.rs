//! Counts what a model writes.

use std::time::{Duration, Instant};

use super::Usage;
use crate::context::tokens;

/// Tokens and writing time for the current question, over all its rounds of tools.
#[derive(Default)]
pub struct Count {
    tokens: usize,
    time: Duration,
    /// Pieces of the part that is being written, until the model gives its own count.
    pieces: usize,
    /// Letters of that part. A piece of a service can hold many tokens.
    letters: usize,
    /// Letters of a call that has not been passed on yet.
    waiting: usize,
    first: Option<Instant>,
}

impl Count {
    pub fn piece(&mut self, letters: usize) {
        self.pieces += 1;
        self.letters += letters;
        self.first.get_or_insert_with(Instant::now);
    }

    pub fn wait_for(&mut self, letters: usize) {
        self.waiting = letters;
        self.first.get_or_insert_with(Instant::now);
    }

    pub fn add(&mut self, usage: Usage) {
        *self = Self {
            tokens: self.tokens + usage.written,
            time: self.time + usage.writing,
            ..Self::default()
        };
    }

    /// Tokens, whether the model has counted them all, and the time.
    pub fn so_far(&self, by_letters: bool) -> (usize, bool, Duration) {
        let writing = self.first.map(|first| first.elapsed()).unwrap_or_default();
        let (new, exact) = match by_letters {
            true => (tokens(self.letters + self.waiting), self.first.is_none()),
            false => (self.pieces, true),
        };
        (self.tokens + new, exact, self.time + writing)
    }
}
