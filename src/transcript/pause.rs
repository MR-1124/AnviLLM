//! The button below an answer that paused, after many rounds of tools or because the user did not allow one.

use super::draw::Visible;
use super::{Block, Message, Role, Transcript};
use crate::{tools, Chip};

const WIDTH: f32 = 86.0;
/// Where the words beside the button begin.
pub(super) const BESIDE_CONTINUE: f32 = WIDTH + 12.0;

impl Transcript {
    /// Only while nothing has been written after it.
    pub(super) fn put_continue(&mut self, index: &mut usize, messages: &[Message]) {
        if let Some(last) = messages.last().filter(|last| !self.streaming && last.paused) {
            let words = match tools::only_denied(&last.tools) {
                true => "It waits for you. You can also write what to do instead",
                false => "It wants to continue. You can also write what to do instead",
            };
            self.put(index, messages.len() - 1, Role::Continue, words, Vec::new());
        }
    }
}

impl Block {
    pub(super) fn push_continue(&self, index: usize, left: f32, out: &mut Visible) {
        out.chips.push(Chip {
            x: left,
            y: self.y,
            w: WIDTH,
            h: 32.0,
            icon: 2,
            label: "Continue".into(),
            block: index as i32,
            button: 0,
            style: 1,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcript::Action;

    #[test]
    fn the_button_goes_when_the_chat_goes_on() {
        let mut transcript = Transcript::new(parley::FontContext::new());
        let paused = Message { text: "Next file.".into(), note: "Paused".into(), paused: true, ..Message::default() };
        let mut chat = vec![Message::user("Read it all"), paused];
        transcript.update(&chat, false);
        let last = transcript.blocks.len() - 1;
        assert!(matches!(transcript.action(last, 0), Some(Action::GoOn)));
        assert_eq!(transcript.visible(0.0, 600.0).chips.len(), 1);
        chat.push(Message::user("Stop there"));
        transcript.update(&chat, false);
        assert!(!transcript.blocks.iter().any(|block| block.role == Role::Continue));
    }
}
