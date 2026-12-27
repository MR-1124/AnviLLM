//! What the model gets to read: the whole chat, as turns.
//!
//! Turns that were sent once only change when a nearly full chat is tidied. A model that keeps
//! what it has read only needs to read what is new until then.

use std::path::{Path, PathBuf};

use crate::effort::Effort;
use crate::files::File;
use crate::tidy::{is_long, REMOVED};
use crate::transcript::Message;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    User,
    Assistant,
    /// The result of one tool call, in the order of the calls.
    Tool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Turn {
    pub role: Role,
    /// For the assistant this is the raw text, with its tool calls. The text of the other
    /// roles can hold anything, so the model must not read control tokens in it.
    pub text: String,
    pub thinking: String,
    /// Files that belong to a user's message: PNG or JPEG.
    pub pictures: Vec<PathBuf>,
}

pub struct Request {
    pub turns: Vec<Turn>,
    pub effort: Effort,
    /// A random name for the chat. Only a cloud service gets to see it.
    pub conversation: String,
}

impl Request {
    pub fn new(chat: &[Message], pictures: &Path, effort: Effort) -> Self {
        let mut turns = Vec::new();
        for message in chat {
            add(&mut turns, message, pictures);
        }
        Self { turns, effort, conversation: String::new() }
    }

    /// For a model that can't look at pictures. Returns how many there are.
    pub(super) fn describe_pictures(&mut self) -> usize {
        let mut all = 0;
        for turn in &mut self.turns {
            let count = std::mem::take(&mut turn.pictures).len();
            all += count;
            if count > 0 {
                let note = format!("[{count} attached picture(s), which you can't see. Say so, and don't guess what they show.]");
                turn.text = format!("{note}\n\n{}", turn.text).trim_end().to_owned();
            }
        }
        all
    }
}

fn add(turns: &mut Vec<Turn>, message: &Message, folder: &Path) {
    let turn = |role: Role, text: &str| Turn {
        role,
        text: text.to_owned(),
        thinking: String::new(),
        pictures: Vec::new(),
    };
    if message.from_user {
        let pictures = message.pictures.iter().map(|picture| folder.join(&picture.name));
        let mut parts: Vec<_> = message.files.iter().map(File::for_model).collect();
        parts.extend((!message.text.is_empty()).then(|| message.text.clone()));
        let text = parts.join("\n\n");
        turns.push(Turn { pictures: pictures.collect(), ..turn(Role::User, &text) });
        return;
    }
    if let Some(check) = &message.check {
        // Not said by anyone, but every model knows how to answer the user's side.
        if !check.for_model.is_empty() {
            let pictures = message.pictures.iter().map(|picture| folder.join(&picture.name));
            turns.push(Turn { pictures: pictures.collect(), ..turn(Role::User, &check.for_model) });
        }
        return;
    }
    // Without calls, `source` can end in a call that was cut off when the user stopped it.
    let text = if message.tools.is_empty() { &message.text } else { &message.source };
    if text.is_empty() && message.thinking.is_empty() {
        return;
    }
    let thinking = if message.hidden.thoughts { "" } else { &message.thinking };
    turns.push(Turn { thinking: thinking.to_owned(), ..turn(Role::Assistant, text) });
    for activity in &message.tools {
        turns.push(turn(Role::Tool, match activity.result.as_str() {
            "" => "No result.",
            result if message.hidden.results && is_long(result) => REMOVED,
            result => result,
        }));
    }
}
