//! A question and its answer. An answer is several messages when tools ran in between.

use std::ops::Range;

use crate::app::{App, NEW_CHAT};
use crate::{pictures, undoing};
use crate::tools::{Activity, State, RUN_COMMAND};
use crate::transcript::{without_call, Message};

/// The question and answer that a message belongs to.
pub fn around(messages: &[Message], at: usize) -> Range<usize> {
    let start = messages[..=at].iter().rposition(|message| message.from_user).unwrap_or(0);
    let next = messages[at + 1..].iter().position(|message| message.from_user);
    start..next.map_or(messages.len(), |next| at + 1 + next)
}

/// All that was answered, as Markdown, without thoughts and tools.
pub fn answer(messages: &[Message], at: usize) -> String {
    let texts = messages[around(messages, at)].iter().filter(|message| !message.from_user);
    let texts = texts.map(|message| without_call(&message.text).trim()).filter(|text| !text.is_empty());
    texts.collect::<Vec<_>>().join("\n\n")
}

/// Tools may have changed files, and those stay as they are.
pub fn changed_files(messages: &[Message]) -> bool {
    let mut calls = messages.iter().flat_map(|message| &message.tools);
    // A command can change files and fail or be stopped afterwards.
    let command = |call: &Activity| call.call.as_ref().is_ok_and(|call| call.tool.name == RUN_COMMAND);
    calls.any(|call| match call.state {
        State::Done => call.changes_files(),
        State::Failed | State::Stopped => command(call),
        _ => false,
    })
}

impl App {
    /// Take messages out of the chat on screen, with their pictures.
    pub fn forget(&mut self, gone: Range<usize>) {
        let folder = self.picture_folder();
        let chat = &mut self.chats[self.current];
        if gone == (0..chat.messages.len()) && chat.named_by_itself() {
            chat.title = NEW_CHAT.to_owned();
        }
        for message in chat.messages.drain(gone) {
            undoing::forget(self.storage.as_ref(), &message);
            for picture in &message.pictures {
                pictures::delete(&folder, &picture.name);
            }
        }
        self.model.stop_ahead();
        // The model has not counted what is left.
        chat.context = None;
        self.transcript.start_over();
    }

    /// Delete a question and its answer for good.
    pub fn delete_exchange(&mut self, at: usize) {
        let gone = around(&self.chats[self.current].messages, at);
        self.forget(gone);
        let chat = &mut self.chats[self.current];
        if !chat.messages.is_empty() {
            self.save_chat();
            return;
        }
        // An empty chat has no file. Otherwise it would come back with the old messages.
        chat.title = NEW_CHAT.to_owned();
        let id = chat.id.clone();
        if let Some(storage) = &self.storage {
            if let Err(error) = storage.delete_chat(&id) {
                self.save_problem = Some(format!("Not deleted: {error}"));
            }
        }
        self.save_list();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Message {
        Message { text: text.to_owned(), ..Message::default() }
    }

    #[test]
    fn an_answer_with_tools_belongs_together() {
        let chat = [said("Welcome"), Message::user("a"), said("I'll look."), said(""), said("Done."), Message::user("b")];
        assert_eq!(around(&chat, 0), 0..1);
        for at in 1..5 {
            assert_eq!(around(&chat, at), 1..5);
        }
        assert_eq!(around(&chat, 5), 5..6);
        assert_eq!(answer(&chat, 1), "I'll look.\n\nDone.");
        assert_eq!(answer(&chat, 5), "");
    }
}
