//! Tells the thoughts from the answer while both arrive in small pieces.

const OPEN: &str = "<think>";
const CLOSE: &str = "</think>";

#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// Nothing but space so far. The answer may still begin with `<think>`.
    Start,
    Thinking,
    Answer,
}

pub struct Splitter {
    part: Part,
    /// The beginning of a tag, or space, that may have to be left out.
    held: String,
}

impl Default for Splitter {
    fn default() -> Self {
        Self::new(false)
    }
}

impl Splitter {
    pub fn new(thinking: bool) -> Self {
        Self { part: if thinking { Part::Thinking } else { Part::Start }, held: String::new() }
    }

    /// Pieces that can be shown, and whether they are thoughts.
    pub fn push(&mut self, piece: &str) -> Vec<(bool, String)> {
        self.held.push_str(piece);
        let mut ready = Vec::new();
        if self.part == Part::Start {
            let text = self.held.trim_start();
            if let Some(rest) = text.strip_prefix(OPEN) {
                self.held = rest.to_owned();
                self.part = Part::Thinking;
            } else if OPEN.starts_with(text) {
                return ready;
            } else {
                self.held = text.to_owned();
                self.part = Part::Answer;
            }
        }
        if self.part == Part::Thinking {
            let Some(end) = self.held.find(CLOSE) else {
                // Space at the end belongs to the thoughts only if more of them follow.
                let tag = self.held.len() - started(&self.held, CLOSE);
                let end = self.held[..tag].trim_end().len();
                let text = self.held.drain(..end).collect::<String>();
                add(&mut ready, true, text);
                return ready;
            };
            add(&mut ready, true, self.held[..end].trim_end().to_owned());
            // The answer begins after the empty lines that follow the thoughts.
            let rest = self.held[end + CLOSE.len()..].trim_start().to_owned();
            self.held = rest;
            self.part = if self.held.is_empty() { Part::Start } else { Part::Answer };
        }
        if self.part == Part::Answer {
            add(&mut ready, false, std::mem::take(&mut self.held));
        }
        ready
    }

    /// Thoughts that are known to be thoughts, so they may quote the tags. What comes with
    /// [`Self::push`] after them is the answer.
    pub fn push_thoughts(&mut self, piece: &str) -> Option<String> {
        self.part = Part::Start;
        self.held.push_str(piece);
        // As above, space at the end waits.
        let end = self.held.trim_end().len();
        (end > 0).then(|| self.held.drain(..end).collect())
    }

    /// What was held back when the model stops writing.
    pub fn finish(&mut self) -> Option<(bool, String)> {
        let rest = std::mem::take(&mut self.held);
        (!rest.trim().is_empty()).then_some((self.part == Part::Thinking, rest))
    }
}

fn add(ready: &mut Vec<(bool, String)>, thinking: bool, text: String) {
    if !text.is_empty() {
        ready.push((thinking, text));
    }
}

/// Length of the start of `tag` that the text ends with.
fn started(text: &str, tag: &str) -> usize {
    (1..tag.len()).rev().find(|&length| text.ends_with(&tag[..length])).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same result for every way to cut the text.
    fn split(thinking: bool, text: &str) -> (String, String) {
        let mut results: Vec<(String, String)> = (1..=text.len())
            .map(|size| {
                let mut splitter = Splitter::new(thinking);
                let mut parts = (String::new(), String::new());
                let mut letters = text.chars().peekable();
                let mut pieces = Vec::new();
                while letters.peek().is_some() {
                    let piece: String = letters.by_ref().take(size).collect();
                    pieces.extend(splitter.push(&piece));
                }
                pieces.extend(splitter.finish());
                for (thinking, text) in pieces {
                    if thinking { parts.0 += &text } else { parts.1 += &text }
                }
                parts
            })
            .collect();
        results.dedup();
        assert_eq!(results.len(), 1, "{results:?}");
        results.remove(0)
    }

    #[test]
    fn finds_the_end_of_the_thoughts() {
        let parts = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(split(true, "Hm, å.\n</think>\n\nHi <b>"), parts("Hm, å.", "Hi <b>"));
        assert_eq!(split(false, "<think>Hm</think>Hi"), parts("Hm", "Hi"));
        assert_eq!(split(false, "\nHi </think>"), parts("", "Hi </think>"));
        assert_eq!(split(true, "cut </thi"), parts("cut </thi", ""));
        assert_eq!(split(false, "<thin"), parts("", "<thin"));
        assert_eq!(split(true, "</think>\n\n<tool_call>"), parts("", "<tool_call>"));
    }
}
