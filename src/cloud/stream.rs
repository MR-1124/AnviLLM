//! Reads an answer while it arrives, as "server-sent events".

use serde_json::Value;

use super::calls::Arriving;

/// Puts pieces of bytes together into lines and gives back what they carry.
#[derive(Default)]
pub struct Lines(Vec<u8>);

impl Lines {
    /// Bytes of a line that has not ended yet.
    pub fn waiting(&self) -> usize {
        self.0.len()
    }

    pub fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        let from = self.0.len();
        self.0.extend_from_slice(bytes);
        let Some(end) = self.0[from..].iter().rposition(|&byte| byte == b'\n').map(|at| from + at + 1) else {
            return Vec::new();
        };
        let whole: Vec<u8> = self.0.drain(..end).collect();
        // Other lines are comments that keep the connection open.
        let text = String::from_utf8_lossy(&whole);
        text.lines().filter_map(|line| line.strip_prefix("data:")).map(|data| data.trim().to_owned()).collect()
    }
}

/// What the window's connection should be told.
#[derive(Debug, PartialEq)]
pub enum Out {
    /// Thoughts. They may quote any tag, so they never go together with the answer.
    Think(String),
    Write(String),
    /// Part of a call that can't be written out yet: the lines and letters that wait.
    Coming { lines: usize, letters: usize },
}

#[derive(Default)]
pub struct Answer {
    calls: Arriving,
    answering: bool,
    /// The service's own counts: read and written.
    pub counts: Option<(usize, usize)>,
    pub ended: bool,
    /// The service stopped it at its limit of tokens.
    pub cut: bool,
}

impl Answer {
    /// Letters of calls. They are kept until the answer ends.
    pub fn waiting(&self) -> usize {
        self.calls.size()
    }

    /// One event. An error is the service's own message.
    pub fn read(&mut self, event: &str) -> Result<Vec<Out>, String> {
        let mut out = Vec::new();
        if event == "[DONE]" {
            self.end(&mut out);
            return Ok(out);
        }
        let Ok(event) = serde_json::from_str::<Value>(event) else {
            return Ok(out);
        };
        if event.get("error").is_some_and(|error| !error.is_null()) {
            return Err(super::problem::read(event.to_string().as_bytes()).1);
        }
        let count = |name: &str| event["usage"][name].as_u64().map(|count| count as usize);
        if let (Some(read), Some(written)) = (count("prompt_tokens"), count("completion_tokens")) {
            self.counts = Some((read, written));
        }
        let choice = &event["choices"][0];
        let new = &choice["delta"];
        let text = |name: &str| new[name].as_str().filter(|text| !text.is_empty());
        // Services call it one or the other. Some send both with the same text.
        if let Some(thoughts) = text("reasoning_content").or(text("reasoning")).filter(|_| !self.answering) {
            out.push(Out::Think(thoughts.to_owned()));
        }
        if let Some(text) = text("content") {
            self.answering = true;
            out.push(Out::Write(text.to_owned()));
        }
        for piece in new["tool_calls"].as_array().into_iter().flatten() {
            self.answering = true;
            let text = self.calls.piece(piece);
            if !text.is_empty() {
                out.push(Out::Write(text));
            }
            out.push({
                let (lines, letters) = self.calls.waiting();
                Out::Coming { lines, letters }
            });
        }
        if let Some(reason) = choice["finish_reason"].as_str() {
            self.end(&mut out);
            self.cut = ["length", "max_tokens"].contains(&reason);
            if reason == "content_filter" {
                return Err("The service stopped this answer because of its rules".to_owned());
            }
        }
        Ok(out)
    }

    fn end(&mut self, out: &mut Vec<Out>) {
        if !self.ended && self.calls.any() {
            out.push(Out::Write(self.calls.finish()));
        }
        self.ended = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_may_be_cut_anywhere() {
        let mut lines = Lines::default();
        let text = ": wait\n\ndata: {\"a\":\"å\"}\r\n\ndata:[DONE]\n\n";
        let found: Vec<String> = text.as_bytes().iter().flat_map(|&byte| lines.push(&[byte])).collect();
        assert_eq!(found, ["{\"a\":\"å\"}", "[DONE]"]);
    }

    #[test]
    fn thoughts_come_before_the_answer_whatever_they_are_called() {
        for name in ["reasoning", "reasoning_content"] {
            let mut answer = Answer::default();
            let event = |delta: &str| format!("{{\"choices\":[{{\"delta\":{delta}}}]}}");
            let mut out = answer.read(&event(&format!("{{\"{name}\":\"Hm\",\"content\":null}}"))).unwrap();
            out.extend(answer.read(&event("{\"content\":\"Hi\"}")).unwrap());
            assert_eq!(out, [Out::Think("Hm".to_owned()), Out::Write("Hi".to_owned())]);
        }
    }

    #[test]
    fn counts_and_errors_are_heard() {
        let mut answer = Answer::default();
        answer.read(r#"{"choices":[],"usage":{"prompt_tokens":10,"completion_tokens":4}}"#).unwrap();
        assert!(answer.counts == Some((10, 4)) && !answer.ended);
        answer.read(r#"{"choices":[{"delta":{},"finish_reason":"stop"}]}"#).unwrap();
        assert!(answer.ended && !answer.cut);
        answer.read(r#"{"choices":[{"delta":{},"finish_reason":"length"}]}"#).unwrap();
        assert!(answer.cut);
        assert_eq!(answer.read(r#"{"error":{"message":"Too busy"}}"#), Err("Too busy".to_owned()));
    }
}
