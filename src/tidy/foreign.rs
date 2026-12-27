//! Thoughts of a cloud model help the model on this computer little, and reading them takes it
//! minutes.

use crate::app::App;
use crate::exchange;
use crate::transcript::Message;

impl App {
    /// Call it before a question goes out. The user can still open the thoughts.
    pub fn leave_out_foreign_thoughts(&mut self) {
        let chat = &mut self.chats[self.current];
        if self.model.cloud().is_none() && hide(&mut chat.messages) {
            // The last count was with them, and by another model.
            chat.context = None;
        }
    }
}

/// True when something was hidden that was read before.
fn hide(messages: &mut [Message]) -> bool {
    let mut changed = false;
    for at in 0..messages.len() {
        if messages[at].thinking.is_empty() || messages[at].hidden.thoughts {
            continue;
        }
        // In chats from before 0.22.2, only the last message of an answer says who wrote it.
        if messages[exchange::around(messages, at)].iter().any(|message| message.cloud) {
            messages[at].hidden.thoughts = true;
            changed = true;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_thoughts_of_the_model_here_are_kept() {
        let thought = |cloud| Message { thinking: "Hm".to_owned(), cloud, ..Message::default() };
        let mut chat = [Message::user("a"), thought(false), thought(true), Message::user("b"), thought(false)];
        assert!(hide(&mut chat));
        assert_eq!(chat.each_ref().map(|message| message.hidden.thoughts), [false, true, true, false, false]);
        assert!(!hide(&mut chat), "once is enough");
    }
}
