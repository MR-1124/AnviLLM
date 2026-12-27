//! Turns the messages of a chat into blocks.

use std::time::Instant;

use super::reaction::{from_tool, reaction_to, start_of, Start};
use super::selection::Position;
use super::{Block, Message, Role, Transcript};
use crate::markdown::{self, Parsed, Style};
use crate::thinking;

impl Transcript {
    /// Bring the blocks in line with the messages. Blocks whose text did not change keep
    /// their layout, so a streamed token only lays out the paragraph it lands in.
    pub fn update(&mut self, messages: &[Message], streaming: bool) {
        let begun = Instant::now();
        self.streaming = streaming;
        let mut index = 0;
        let mut start = 0;
        if streaming {
            // Only the answer to the last question can change while it is written.
            if let Some(last) = self.blocks.iter().rposition(|block| block.role.asked()) {
                start = self.blocks[last].message;
                index = self.blocks.iter().position(|block| block.message == start).unwrap_or(0);
            }
        }
        // Whether the thoughts of this answer are open. `None` before the first ones.
        let mut thoughts = None;
        // Whether the emoji at the start of the next text goes to the question.
        let mut starts = false;
        let mut group = Vec::new();
        for (number, message) in messages.iter().enumerate().skip(start) {
            if message.from_user {
                self.put_group(&mut index, &mut group, messages);
                thoughts = None;
                starts = from_tool(&messages[number + 1..]).is_none();
                if !message.pictures.is_empty() {
                    let role = Role::Pictures(message.pictures.clone());
                    self.put(&mut index, number, role, "", Vec::new());
                }
                self.put_files(&mut index, number, &message.files);
                if message.text.is_empty() {
                    continue;
                }
                let reaction = reaction_to(&messages[number + 1..], streaming);
                self.put(&mut index, number, Role::User { reaction }, &message.text, Vec::new());
                continue;
            }
            if !message.thinking.is_empty() {
                // One line folds the thoughts of the whole answer.
                let open = thoughts.unwrap_or_else(|| {
                    let open = self.show_thoughts != self.clicked_thoughts.contains(&number);
                    let label = thinking::label(messages, number, streaming);
                    self.put(&mut index, number, Role::ThinkingToggle { open }, &label, Vec::new());
                    open
                });
                thoughts = Some(open);
                if open {
                    self.put_group(&mut index, &mut group, messages);
                    self.put(&mut index, number, Role::Thinking, &message.thinking, Vec::new());
                }
            }
            let writing = streaming && number + 1 == messages.len();
            let mut text = message.text.as_str();
            if !text.is_empty() && std::mem::take(&mut starts) {
                text = match start_of(text, streaming) {
                    Start::Text => text,
                    Start::Unknown => "",
                    Start::Emoji(_, rest) => rest,
                };
            }
            for Parsed { kind, text, spans } in markdown::parse(text, writing) {
                self.put_group(&mut index, &mut group, messages);
                self.put(&mut index, number, Role::Reply(kind), &text, spans);
            }
            if let Some(check) = &message.check {
                self.put_group(&mut index, &mut group, messages);
                self.put_check(&mut index, number, message, check);
            }
            self.put_tools(&mut index, number, messages, &mut group);
            // The buttons of an answer stand on its last line, so one that broke off needs one too.
            let ended = messages.get(number + 1).map_or(!streaming, |next| next.from_user);
            if ended || !message.note.is_empty() {
                self.put_group(&mut index, &mut group, messages);
                if ended {
                    self.put_changed(&mut index, number, messages);
                }
                self.put(&mut index, number, Role::Footer, &message.note, Vec::new());
            }
            if !message.tidied.is_empty() {
                self.put_group(&mut index, &mut group, messages);
                self.put(&mut index, number, Role::Tidied, &message.tidied, Vec::new());
            }
        }
        self.put_group(&mut index, &mut group, messages);
        self.put_continue(&mut index, messages);
        self.changed |= self.blocks.len() > index;
        self.blocks.truncate(index);
        if let Some((from, to)) = self.selection {
            let valid = |at: Position| {
                self.blocks.get(at.block).is_some_and(|block| block.text.is_char_boundary(at.byte))
            };
            if !valid(from) || !valid(to) {
                self.selection = None;
            }
        }
        self.place();
        let now = Instant::now();
        self.pace.done(now - begun, now);
    }

    pub(super) fn put(
        &mut self,
        index: &mut usize,
        message: usize,
        role: Role,
        text: &str,
        spans: Vec<(std::ops::Range<usize>, Style)>,
    ) {
        let same = self.blocks.get(*index).is_some_and(|block| {
            block.role == role
                && block.message == message
                && block.text == text
                && block.spans == spans
        });
        if !same {
            self.changed = true;
            let block = Block {
                role,
                message,
                text: text.to_owned(),
                spans,
                layout: None,
                y: 0.0,
                height: 0.0,
                text_at: (0.0, 0.0),
                text_size: (0.0, 0.0),
                slot: Default::default(),
            };
            match self.blocks.get_mut(*index) {
                Some(slot) => *slot = block,
                None => self.blocks.push(block),
            }
        }
        *index += 1;
    }
}
