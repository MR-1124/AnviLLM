//! Finds the question or answer below the mouse.

use super::{Block, Role, Transcript};

/// The space above a question belongs to it, because its buttons are there.
const ABOVE: f32 = 26.0;

/// Between the last line of an answer and its buttons. Without words, the first drawing stands
/// where the text of the answer begins.
const AFTER_LINE: f32 = 10.0;
const NO_WORDS: f32 = -6.0;

/// A question, or a whole answer with its tools.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Section {
    /// Its first message.
    pub message: usize,
    pub question: bool,
    pub top: f32,
    pub bottom: f32,
    /// Where the buttons of an answer stand: right of its last line, at the middle of it.
    pub end: (f32, f32),
}

impl Transcript {
    pub fn section_at(&self, y: f32) -> Option<Section> {
        let at = self.blocks.iter().rposition(|block| block.y - ABOVE <= y)?;
        let question = self.blocks[at].role.asked();
        let message = self.blocks[at].message;
        let same = |block: &&Block| block.role.asked() == question && (!question || block.message == message);
        let first = self.blocks[..=at].iter().rev().take_while(same).last()?;
        let rest = || self.blocks[at..].iter().take_while(same);
        let last = rest().last()?;
        let bottom = last.y + last.height;
        let line = rest().find(|block| block.role == Role::Footer).unwrap_or(last);
        let after = if line.text_size.0 > 0.0 { line.text_size.0 + AFTER_LINE } else { NO_WORDS };
        let end = (line.text_at.0 + after, line.y + line.height * 0.5);
        (y <= bottom + ABOVE).then_some(Section { message: first.message, question, top: first.y, bottom, end })
    }

    /// The right edge of everything that is written.
    pub fn right(&self) -> f32 {
        let (left, width) = self.column();
        left + width
    }
}

#[cfg(test)]
mod tests {
    use crate::transcript::{Message, Transcript};

    #[test]
    fn every_answer_has_a_last_line_for_its_buttons() {
        let answer = |note: &str| Message { text: "Hi!".to_owned(), note: note.to_owned(), ..Message::default() };
        let mut chat = vec![Message::user("One"), answer("Done"), Message::user("Two"), answer("")];
        let mut transcript = Transcript::new(parley::FontContext::new());
        transcript.set_width(800.0);
        transcript.update(&chat, false);
        let sections: Vec<_> = (0..400).filter_map(|y| transcript.section_at(y as f32)).collect();
        for number in 0..4 {
            let section = sections.iter().find(|section| section.message == number).unwrap();
            assert_eq!(section.question, number % 2 == 0);
            if !section.question {
                assert!(section.end.1 > section.top + 25.0 && section.end.1 < section.bottom, "{section:?}");
                // The mouse can go there without leaving the answer.
                assert_eq!(transcript.section_at(section.end.1).unwrap().message, number);
            }
        }
        let height = transcript.height;
        chat[3].note = "Done".to_owned();
        transcript.update(&chat, false);
        assert_eq!(transcript.height, height);
    }
}
