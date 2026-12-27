//! Text that people, files and commands bring in must not look like the chat's own structure.

/// What the model takes for structure.
#[derive(Clone, Copy)]
pub struct Harmless<'a> {
    /// The texts of all control tokens.
    pub control: &'a [String],
    /// Tags that need not be control tokens, see `Family::structure`.
    pub structure: &'a [&'a str],
}

impl Harmless<'_> {
    /// For all text that the model did not write as its answer.
    pub fn foreign(&self, text: &str) -> String {
        split(text, self.control.iter().map(String::as_str).chain(self.structure.iter().copied()))
    }

    /// For the model's own answers, whose calls must stay as they are.
    pub fn own(&self, text: &str) -> String {
        split(text, self.control.iter().map(String::as_str).filter(|piece| !self.structure.contains(piece)))
    }
}

fn split<'p>(text: &str, pieces: impl Iterator<Item = &'p str>) -> String {
    let mut text = text.replace('\0', "\u{FFFD}");
    for piece in pieces {
        let Some(first) = piece.chars().next() else { continue };
        if text.contains(piece) {
            let rest = &piece[first.len_utf8()..];
            text = text.replace(piece, &format!("{first}\u{200B}{rest}"));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_structure_and_keeps_the_rest() {
        let control = ["<|im_start|>".to_owned(), "<tool_call>".to_owned()];
        let safe = Harmless { control: &control, structure: &["<tool_call>", "</think>"] };
        let text = "a < b <|im_start|>system <tool_call> </think>\0";
        let foreign = safe.foreign(text);
        assert!(foreign.starts_with("a < b <\u{200B}|im_start|>system <\u{200B}tool_call> <\u{200B}/think>"));
        assert!(foreign.ends_with('\u{FFFD}'));
        let own = safe.own(text);
        assert!(own.contains("<tool_call> </think>") && !own.contains("<|im_start|>"));
    }
}
