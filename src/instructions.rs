//! What the user wants the model to know in every chat of a project.
//!
//! They stand at the start of the chat's first question, right after the text that all chats
//! share, so the model can keep what it has read of that. They are not saved with the chat: a
//! change counts from the next question on, also in old chats. Tidying never drops them.

use crate::app::App;
use crate::context::LETTERS_IN_TOKEN;
use crate::files::File;
use crate::new_tools;
use crate::transcript::Message;
use crate::undoing;

/// More would take too much of the context away from every chat.
pub const MOST_LETTERS: usize = 12_000;

impl App {
    /// The instructions for the chat on screen, or nothing.
    pub fn project_instructions(&self) -> &str {
        let project = self.chats[self.current].project;
        project.map_or("", |project| self.projects[project].instructions.as_str())
    }

    /// The chat on screen as the model reads it. While tools run for a question, its instructions
    /// stay the same.
    pub fn chat_for_model(&self) -> Vec<Message> {
        let mut messages = with_instructions(&self.chats[self.current].messages, &self.instructions);
        undoing::add_told(&mut messages);
        new_tools::add_new(&mut messages);
        messages
    }
}

fn with_instructions(messages: &[Message], instructions: &str) -> Vec<Message> {
    let mut messages = messages.to_vec();
    if let Some(first) = messages.iter_mut().find(|message| message.from_user) {
        first.files.splice(0..0, File::from_instructions(instructions));
    }
    messages
}

/// Instructions are plain text, which has about four letters in a token.
pub fn tokens(instructions: &str) -> usize {
    instructions.trim().chars().count().div_ceil(LETTERS_IN_TOKEN + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_stand_before_the_first_question_only() {
        let welcome = Message { text: "Welcome".to_owned(), ..Message::default() };
        let chat = [welcome, Message::user("One"), Message::user("Two")];
        let sent = with_instructions(&chat, "Speak Swedish.");
        assert!(sent[0].files.is_empty() && sent[2].files.is_empty());
        assert!(sent[1].files[0].for_model().contains("Speak Swedish."));
        assert!(chat[1].files.is_empty(), "the saved chat stays as it is");
        assert!(with_instructions(&chat, "  ")[1].files.is_empty());
        assert_eq!(tokens(&"a".repeat(9)), 3);
    }
}
