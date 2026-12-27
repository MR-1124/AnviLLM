//! Numbers about the last answer, measured where it arrives.

use std::time::{Duration, Instant};

use crate::app::App;
use crate::engine::{State, Usage};

/// Starting costs the same for every prompt, so the speed of a shorter one would look too low.
const WORTH_MEASURING: usize = 500;

#[derive(Default)]
pub struct Stats {
    /// Id of the chat, because the numbers are only shown there.
    chat: String,
    /// When the question was sent, until the first word comes. `None` when the model was still
    /// loading, because then the wait says nothing about its speed.
    asked: Option<Instant>,
    pub first_word: Option<Duration>,
    /// Thoughts included, over all rounds of tools.
    pub written: usize,
    pub writing: Duration,
    /// Tokens that were really read, without those the model still knew, and the time for that.
    pub read: Option<(usize, Duration)>,
    /// The last round ended because there was no room for more tokens.
    pub cut: bool,
    /// Pictures that the model did not get to see in the last round.
    pub unseen: usize,
}

impl Stats {
    pub fn start(chat: &str, model: State) -> Self {
        let asked = matches!(model, State::Ready(_)).then(Instant::now);
        Self { chat: chat.to_owned(), asked, ..Self::default() }
    }

    pub fn word(&mut self) {
        if let Some(asked) = self.asked.take() {
            self.first_word = Some(asked.elapsed());
        }
    }

    pub fn add(&mut self, usage: Usage) {
        self.written += usage.written;
        self.writing += usage.writing;
        self.cut = usage.cut;
        self.unseen = usage.unseen;
        if let Some((tokens, time)) = usage.read.filter(|(tokens, _)| *tokens >= WORTH_MEASURING) {
            let (before, long) = self.read.unwrap_or_default();
            self.read = Some((before + tokens, long + time));
        }
    }

    /// For the line below an answer. Empty when there is nothing to say.
    pub fn prefill(&self) -> String {
        self.read.map_or(String::new(), |(tokens, time)| {
            format!(" · prefill {:.0} tok/s", tokens as f32 / time.as_secs_f32().max(0.001))
        })
    }
}

impl App {
    /// About the last answer in the chat on screen, if the model has finished one there.
    pub fn stats(&self) -> Option<&Stats> {
        Some(&self.stats).filter(|stats| stats.written > 0 && stats.chat == self.chats[self.current].id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefill_counts_only_prompts_that_say_something() {
        let mut stats = Stats::default();
        let read = |tokens, ms| Usage { read: Some((tokens, Duration::from_millis(ms))), ..Usage::default() };
        stats.add(read(120, 2_000));
        stats.add(Usage::default());
        assert_eq!(stats.prefill(), "");
        stats.add(read(3_000, 14_000));
        stats.add(read(1_000, 6_000));
        assert_eq!(stats.prefill(), " · prefill 200 tok/s");
    }
}
