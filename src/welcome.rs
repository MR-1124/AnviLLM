//! The first chat of a new user. It belongs to the window, no model wrote it.

use crate::app::{App, Chat};
use crate::transcript::Message;

const TITLE: &str = "Welcome to AnviLLM";
const NOTE: &str = "Written by the window";
const QUESTION: &str = "What can this window do?";
const ANSWER: &str = "\
This is **AnviLLM**. The model runs on this computer, and nothing you write leaves it \
unless you pick a cloud model yourself.

## Things to try

- No model yet? Press *Auto tune* at the bottom left. It finds one for this computer, downloads it and sets everything up.
- Ask something. While the model is still loading, your message waits for it.
- Add a project with the plus next to *Projects*, and ask about the files in its folder. Chats \
without a project have a sandbox folder of their own.
- Before a tool changes a file, you see the change and decide. `Shift+Tab` switches between \
Default, Auto and YOLO.
- Type `/` for all commands. The plus next to the message box adds images, text files, PDF and Word files.
- Press `Ctrl+B` and send a message to watch the experts at work.

All keyboard shortcuts are under *Help* in the menu at the top left.";

/// Versions before 0.8.1 began with this, which is only true for prepared replies.
const OLD_TITLE: &str = "Welcome to the prototype";
const OLD_START: &str = "This is a **working mock-up**";

fn answer() -> Message {
    Message { text: ANSWER.to_owned(), note: NOTE.to_owned(), ..Message::default() }
}

pub fn chat() -> Chat {
    let messages = vec![Message::user(QUESTION), answer()];
    Chat { title: TITLE.to_owned(), messages, ..Chat::new(None) }
}

impl App {
    /// Correct the title of a saved welcome from an older version.
    pub fn renew_welcome_title(&mut self) {
        let real = !self.model.simulated();
        for chat in self.chats.iter_mut().filter(|chat| real && chat.title == OLD_TITLE) {
            chat.title = TITLE.to_owned();
        }
    }
}

/// There is nothing in the chat but what the window wrote itself.
pub fn is_all(messages: &[Message]) -> bool {
    matches!(messages, [_, answer] if answer.note == NOTE)
}

/// Correct its text. Everything after it stays.
pub fn renew(messages: &mut [Message]) {
    let old = |message: &&mut Message| !message.from_user && message.text.starts_with(OLD_START);
    if let Some(message) = messages.get_mut(1).filter(old) {
        *message = answer();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_old_welcome_is_renewed() {
        let old = Message { text: format!("{OLD_START} of"), ..Message::default() };
        let mut chat = vec![Message::user("a"), old, Message::user(OLD_START), Message::default()];
        renew(&mut chat);
        assert_eq!(chat[1].text, ANSWER);
        assert_eq!((chat.len(), chat[2].text.as_str()), (4, OLD_START));
        renew(&mut chat[2..]);
        assert_eq!(chat[3].text, "");
    }
}
