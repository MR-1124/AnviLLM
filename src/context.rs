//! How full the model's context is, and the ring in the message box that shows it.

use std::sync::OnceLock;

use slint::ComponentHandle;

use crate::app::{App, Shared};
use crate::engine;
use crate::menus::{self, Kind};
use crate::tidy::letters;
use crate::tools::{added, skill};
use crate::transcript::Message;
use crate::{AppWindow, Context};

/// Text has about four, code and numbers about three. Too full is worse than too empty.
pub const LETTERS_IN_TOKEN: usize = 3;

/// Plain text and thoughts, when nobody has counted.
pub fn tokens(letters: usize) -> usize {
    letters.div_ceil(LETTERS_IN_TOKEN + 1)
}

/// The model's own count after an answer, and how long the chat was then. What was added since
/// is guessed from its letters.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Counted {
    tokens: usize,
    letters: usize,
}

impl Counted {
    pub fn new(tokens: usize, messages: &[Message]) -> Self {
        Self { tokens, letters: all_letters(messages) }
    }
}

fn all_letters(messages: &[Message]) -> usize {
    messages.iter().map(letters).sum()
}

/// Tokens in use, and whether the model has counted all of them.
fn used(messages: &[Message], counted: Option<Counted>, instructions: usize) -> (usize, bool) {
    let letters = all_letters(messages);
    match counted {
        Some(counted) => {
            let added = letters.saturating_sub(counted.letters);
            (counted.tokens + added / LETTERS_IN_TOKEN, added == 0)
        }
        None => ((instructions + letters) / LETTERS_IN_TOKEN, false),
    }
}

/// Letters of what a real model reads before every chat. This is asked for every picture of the brain,
/// so the long part is counted once.
fn instructions() -> usize {
    static LETTERS: OnceLock<usize> = OnceLock::new();
    *LETTERS.get_or_init(engine::own_letters) + added::letters() + skill::letters()
}

impl App {
    /// Tokens in the chat on screen, and whether the model has counted all of them.
    pub fn context_used(&self) -> (usize, bool) {
        let chat = &self.chats[self.current];
        used(&chat.messages, chat.context, self.instruction_letters())
    }

    /// Letters that every question in this chat brings along: for the model, and of the project.
    pub fn instruction_letters(&self) -> usize {
        let shared = if self.model.simulated() { 0 } else { instructions() };
        shared + self.project_instructions().len()
    }

    /// How full the context is, from 0 to 1.
    pub fn context_part(&self) -> f32 {
        let size = self.model.info().map_or(f32::INFINITY, |info| info.context_tokens as f32);
        (self.context_used().0 as f32 / size).min(1.0)
    }
}

/// A click on the ring opens the numbers.
pub fn connect(ui: &AppWindow, app: &Shared) {
    let (weak, app) = (ui.as_weak(), app.clone());
    ui.global::<Context>().on_open(move || menus::toggle(&weak.unwrap(), &app, Kind::Context));
}

/// Bring the ring up to date. Whole percents, so that it is only drawn again when it changes.
pub fn show(ui: &AppWindow, app: &App) {
    let ring = ui.global::<Context>();
    ring.set_part((app.context_part() * 100.0).round() / 100.0);
    ring.set_text(match app.model.info() {
        Some(info) => describe(app.context_used(), info.context_tokens).into(),
        None => "Shows how full the chat is, once the model is loaded".into(),
    });
}

fn describe((used, exact): (usize, bool), size: usize) -> String {
    let percent = (used * 100).checked_div(size).unwrap_or(0).min(100);
    let about = if exact { "" } else { "about " };
    format!("Chat {percent}% full · {about}{} of {} tokens", grouped(used), grouped(size))
}

/// 32768 as "32,768".
pub fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at) % 3 == 0 {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_added_since_the_count_is_guessed() {
        let mut chat = vec![Message::user(&"a".repeat(300))];
        assert_eq!(used(&chat, None, 3_000), (1_100, false));
        let counted = Some(Counted::new(900, &chat));
        assert_eq!(used(&chat, counted, 3_000), (900, true));
        chat.push(Message::user(&"b".repeat(600)));
        assert_eq!(used(&chat, counted, 3_000), (1_100, false));
    }

    #[test]
    fn says_it_in_words() {
        assert_eq!(describe((3_354, true), 32_768), "Chat 10% full · 3,354 of 32,768 tokens");
        assert_eq!(describe((900, false), 32_768), "Chat 2% full · about 900 of 32,768 tokens");
        assert_eq!(describe((40_000, true), 32_768), "Chat 100% full · 40,000 of 32,768 tokens");
        assert_eq!(grouped(1_048_576), "1,048,576");
    }
}
