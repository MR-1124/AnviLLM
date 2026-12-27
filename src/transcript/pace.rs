//! How often an answer is laid out while it is written. A long block of code is laid out as a whole
//! for every new word, which can take longer than the time until the next look. Then the screen
//! follows a little later, and the window stays quick.

use std::time::{Duration, Instant};

use super::{Message, Transcript};

/// Laying out may take one part of this many of the time.
const SHARE: u32 = 5;
/// Shorter than a look of the stream, so it never waits.
const QUICK: Duration = Duration::from_millis(8);
/// Text never comes later than this.
const LONGEST: Duration = Duration::from_millis(500);

#[derive(Default)]
pub(super) struct Pace {
    next: Option<Instant>,
    /// Something was written that is not laid out yet.
    behind: bool,
}

impl Pace {
    pub(super) fn done(&mut self, took: Duration, now: Instant) {
        self.behind = false;
        self.next = (took > QUICK).then(|| now + (took * (SHARE - 1)).min(LONGEST));
    }

    fn due(&self, now: Instant) -> bool {
        self.next.is_none_or(|next| now >= next)
    }
}

impl Transcript {
    /// Bring the answer up to date, or leave it for a later look when the last time took long.
    pub fn update_in_time(&mut self, messages: &[Message]) {
        match self.pace.due(Instant::now()) {
            true => self.update(messages, true),
            false => self.pace.behind = true,
        }
    }

    /// Nothing new was written, so there may be time for what was left.
    pub fn catch_up(&mut self, messages: &[Message]) {
        if self.pace.behind {
            self.update_in_time(messages);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_layouts_come_less_often() {
        let (mut pace, now) = (Pace::default(), Instant::now());
        let after = |ms| now + Duration::from_millis(ms);
        assert!(pace.due(now));
        pace.done(Duration::from_millis(5), now);
        assert!(pace.due(now));
        pace.done(Duration::from_millis(30), now);
        assert!(!pace.due(after(119)) && pace.due(after(120)));
        pace.done(Duration::from_secs(3), now);
        assert!(!pace.due(after(499)) && pace.due(after(500)));
    }

    #[test]
    fn what_was_left_out_comes_later() {
        let mut transcript = Transcript::new(parley::FontContext::new());
        let mut chat = vec![Message::user("Hi"), Message { text: "One".to_owned(), ..Message::default() }];
        transcript.update(&chat, true);
        transcript.pace.next = Some(Instant::now() + Duration::from_secs(60));
        chat[1].text += " two";
        transcript.update_in_time(&chat);
        assert!(transcript.pace.behind && transcript.blocks[1].text == "One");
        transcript.pace.next = None;
        transcript.catch_up(&chat);
        assert!(!transcript.pace.behind && transcript.blocks[1].text == "One two");
    }
}
