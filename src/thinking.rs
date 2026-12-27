//! How long the model thought before an answer. Reading, tools and writing don't count.

use std::time::Instant;

use crate::exchange;
use crate::transcript::Message;

/// Runs while thoughts arrive.
#[derive(Default)]
pub struct Stopwatch(Option<Instant>);

impl Stopwatch {
    pub fn start(&mut self) {
        self.0.get_or_insert_with(Instant::now);
    }

    /// Add the time to the message, if it was running.
    pub fn stop(&mut self, message: &mut Message) {
        if let Some(since) = self.0.take() {
            let time = since.elapsed().as_millis() as u32;
            message.thought_ms = Some(message.thought_ms.unwrap_or(0) + time);
        }
    }
}

/// The line that opens the thoughts of an answer. Older chats don't know how long it took.
pub fn label(messages: &[Message], at: usize, writing: bool) -> String {
    let whole = exchange::around(messages, at);
    let first = &messages[at];
    let unfinished = writing && at + 1 == messages.len() && first.source.is_empty() && first.tools.is_empty();
    if unfinished {
        return "Thinking".to_owned();
    }
    match time(&messages[whole]) {
        Some(time) => format!("Thought for {}", words(time)),
        None => "Thoughts".to_owned(),
    }
}

/// Milliseconds of all thoughts together.
pub fn time(messages: &[Message]) -> Option<u32> {
    messages.iter().filter_map(|message| message.thought_ms).reduce(|a, b| a + b)
}

pub fn words(milliseconds: u32) -> String {
    match (milliseconds + 500) / 1000 {
        0 => "a moment".to_owned(),
        1 => "1 second".to_owned(),
        seconds if seconds < 60 => format!("{seconds} seconds"),
        seconds => match (seconds / 60, seconds % 60) {
            (minutes, 0) => format!("{minutes} min"),
            (minutes, rest) => format!("{minutes} min {rest} s"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_how_long_the_whole_answer_took() {
        let thought = |time| Message { thinking: "Hm".to_owned(), thought_ms: time, ..Message::default() };
        let chat = [Message::user("a"), thought(Some(8_200)), thought(Some(4_100)), Message::user("b"), thought(None)];
        assert_eq!(label(&chat, 1, true), "Thought for 12 seconds");
        assert_eq!(label(&chat, 4, true), "Thinking");
        let writes = [Message { source: "<tool_call>".to_owned(), ..thought(Some(19_000)) }];
        assert_eq!(label(&writes, 0, true), "Thought for 19 seconds");
        assert_eq!(label(&chat, 4, false), "Thoughts");
        assert_eq!([300, 900, 60_000, 72_000].map(words), ["a moment", "1 second", "1 min", "1 min 12 s"]);
    }
}
