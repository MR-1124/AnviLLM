//! "8 files changed", one quiet line below an answer with "Undo" beside it. A click on the words
//! shows the files, each with an "Undo" of its own. What a click does is in `src/undoing/changed.rs`.

use super::draw::Visible;
use super::tools::Part;
use super::{Action, Block, Message, Place, Role, Transcript};
use crate::undoing;
use crate::Chip;

/// The number of the button. The line itself is 0.
const UNDO: i32 = 1;
const WIDTH: f32 = 46.0;
/// Room for the arrow behind the words, and without one.
const ARROW: f32 = 30.0;
const NO_ARROW: f32 = 6.0;

#[derive(Clone, PartialEq)]
pub(super) struct ChangedLine {
    place: Place,
    /// Whether the files are shown. `None` when there is nothing to unfold.
    open: Option<bool>,
    /// The button says "Redo".
    undone: bool,
    /// One file of the list, or `None` for all of them.
    file: Option<usize>,
}

impl ChangedLine {
    pub(super) fn inset(&self) -> f32 {
        if self.file.is_some() { 18.0 } else { 0.0 }
    }

    /// What the words can't use.
    pub(super) fn taken(&self) -> f32 {
        self.inset() + ARROW + WIDTH
    }

    pub(super) fn action(&self, button: i32) -> Option<Action> {
        match button {
            UNDO => Some(Action::Undo { message: self.place.message, file: self.file }),
            _ => self.open.map(|_| Action::Fold(self.place)),
        }
    }
}

impl Transcript {
    /// `message` is the last one of a finished answer.
    pub(super) fn put_changed(&mut self, index: &mut usize, message: usize, messages: &[Message]) {
        let files = undoing::files(messages, message);
        if files.is_empty() {
            return;
        }
        let place = Place { message, call: 0, part: Part::Changed };
        let open = (files.len() > 1).then(|| self.toggled.contains(&place));
        let undone = files.iter().all(|file| file.undone);
        let line = ChangedLine { place, open, undone, file: None };
        self.put(index, message, Role::Changed(line), &undoing::headline(&files), Vec::new());
        if open != Some(true) {
            return;
        }
        for (number, file) in files.iter().enumerate() {
            let line = ChangedLine { place, open: None, undone: file.undone, file: Some(number) };
            let label = format!("{}{}", file.label, if file.undone { " · undone" } else { "" });
            self.put(index, message, Role::Changed(line), &label, Vec::new());
        }
    }
}

impl Block {
    pub(super) fn push_changed(&self, line: &ChangedLine, index: usize, left: f32, out: &mut Visible) {
        let chip = |x, w, icon, label: &str, button| Chip {
            x,
            y: self.y - 3.0,
            w,
            h: self.height + 6.0,
            icon,
            label: label.into(),
            block: index as i32,
            button,
            style: 0,
        };
        let words = self.text_size.0;
        if let Some(open) = line.open {
            out.chips.push(chip(left - 6.0, words + ARROW + 4.0, if open { 4 } else { 3 }, "", 0));
        }
        let after = left + line.inset() + words + if line.open.is_some() { ARROW } else { NO_ARROW };
        out.chips.push(chip(after, WIDTH, 2, if line.undone { "Redo" } else { "Undo" }, UNDO));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::undoing::change;

    fn lines(transcript: &Transcript) -> Vec<(usize, String)> {
        let blocks = transcript.blocks.iter().enumerate();
        blocks.filter(|(_, block)| matches!(block.role, Role::Changed(_))).map(|(at, block)| (at, block.text.clone())).collect()
    }

    #[test]
    fn one_line_that_unfolds_below_a_finished_answer() {
        let ids = [(); 2].map(|()| crate::storage::new_id());
        let tools = vec![change(&ids[0], "a.txt", false), change(&ids[1], "b.txt", true)];
        let chat = [
            Message::user("Go"),
            Message { tools, ..Message::default() },
            Message { text: "Done.".to_owned(), note: "Done".to_owned(), ..Message::default() },
        ];
        let mut transcript = Transcript::new(parley::FontContext::new());
        transcript.update(&chat, true);
        assert!(lines(&transcript).is_empty(), "not before the answer is done");
        transcript.update(&chat, false);
        let shown = lines(&transcript);
        assert_eq!(shown.len(), 1);
        let at = shown[0].0;
        assert!(at + 2 == transcript.blocks.len() && transcript.blocks[at + 1].role == Role::Footer);
        assert!(matches!(transcript.action(at, UNDO), Some(Action::Undo { message: 2, file: None })));
        let Some(Action::Fold(place)) = transcript.action(at, 0) else { panic!("it unfolds") };
        transcript.fold(place);
        transcript.update(&chat, false);
        let shown = lines(&transcript);
        assert_eq!((shown[1].1.as_str(), shown[2].1.as_str()), ("a.txt", "b.txt · undone"));
        assert!(matches!(transcript.action(at + 2, UNDO), Some(Action::Undo { message: 2, file: Some(1) })));
        assert!(transcript.action(at + 2, 0).is_none());
    }
}
