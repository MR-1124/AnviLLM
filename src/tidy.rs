//! Makes room in a chat that is nearly full, without taking anything away from the user.
//!
//! Only what the model reads gets shorter: first old tool results, then old thoughts. What the
//! user wrote and what the model answered always stays. A line in the chat says what is gone.

mod foreign;
mod letters;
mod long_task;

use letters::long_results;
pub use letters::{is_long, letters, parts};

use crate::app::App;
use crate::context::{Counted, LETTERS_IN_TOKEN};
use crate::transcript::Message;

/// Where tidying starts and where it stops, as parts of the context. These are first guesses, to
/// be tested with the real model. After tidying it has to read the chat again, so this should
/// happen rarely and then free a lot.
pub const START: f32 = 0.75;
const STOP: f32 = 0.45;
/// While the user waits for an answer, reading again costs time, so that waits longer.
const START_LATE: f32 = 0.85;
/// Less than this is not worth reading the chat again.
const LEAST: f32 = 0.1;
/// From here on the user should know when nothing more can be tidied.
const FULL: f32 = 0.9;
/// Names in the line of the chat.
const MOST_NAMES: usize = 12;

/// What the model reads instead of an old result.
pub const REMOVED: &str = "[This old result was removed to make room. Use the tool again if you need it.]";
pub const NO_ROOM: &str = "This chat is nearly full, and there is nothing left to tidy. A new chat \
                           gives the model room again.";

/// Parts of a message that the model does not read any more.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Hidden {
    pub results: bool,
    pub thoughts: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Moment {
    AfterAnswer,
    /// `early`: the switch "Make room early in long jobs" is on.
    BetweenTools { early: bool },
    /// A question is about to be added.
    BeforeQuestion,
    /// The user wants room now, however full the chat is.
    Asked,
}

/// Tidy the chat if it is nearly full. `context` tokens of `size` are used. Returns about how
/// many are used afterwards.
pub fn tidy(messages: &mut [Message], context: usize, size: usize, moment: Moment) -> Option<usize> {
    let long_task = (moment == Moment::BetweenTools { early: true }).then(|| long_task::question(messages, size)).flatten();
    let start = match moment {
        Moment::AfterAnswer => START,
        _ if long_task.is_some() => long_task::START,
        Moment::BetweenTools { .. } | Moment::BeforeQuestion => START_LATE,
        Moment::Asked => 0.0,
    };
    let part = context as f32 / size.max(1) as f32;
    if part < start {
        return None;
    }
    let from = long_task.unwrap_or(0);
    let per_letter = tokens_per_letter(&messages[from..], context);
    let wanted = match moment {
        Moment::Asked => usize::MAX,
        _ => ((part - STOP) * size as f32 / per_letter) as usize,
    };
    let old = old_messages(messages, moment);
    let mut freed = 0;
    let mut hidden: Vec<Hidden> = messages.iter().map(|message| message.hidden).collect();
    for results in [true, false] {
        for (message, hidden) in messages[..old].iter().zip(&mut hidden).skip(from) {
            if freed >= wanted {
                break;
            }
            let (letters, hide) = match results {
                true => (long_results(message), &mut hidden.results),
                false => (message.thinking.len(), &mut hidden.thoughts),
            };
            if letters > 0 && !*hide {
                *hide = true;
                freed += letters;
            }
        }
    }
    let freed_tokens = (freed as f32 * per_letter) as usize;
    let worth_it = match moment {
        Moment::Asked => freed > 0,
        _ => freed_tokens as f32 >= LEAST * size as f32,
    };
    if !worth_it {
        let known = messages.iter().any(|message| message.tidied == NO_ROOM);
        if let Some(last) = messages.last_mut().filter(|_| part >= FULL && !known) {
            last.tidied = NO_ROOM.to_owned();
        }
        return None;
    }
    let line = describe(messages, &hidden);
    for (message, hidden) in messages.iter_mut().zip(hidden) {
        message.hidden = hidden;
    }
    messages.last_mut()?.tidied = line;
    Some(context - freed_tokens.min(context))
}

impl App {
    /// Tidy the chat on screen if it is nearly full, or if the user asks. Says whether it did.
    pub fn make_room(&mut self, moment: Moment) -> bool {
        self.make_room_for(0, moment)
    }

    /// While the model works with its tools.
    pub fn make_room_between_tools(&mut self) {
        self.make_room(Moment::BetweenTools { early: self.room_early });
    }

    /// The same for a question that is about to be added, which can bring long files.
    pub fn make_room_for_question(&mut self, question: &Message) {
        self.make_room_for(letters(question) / LETTERS_IN_TOKEN, Moment::BeforeQuestion);
    }

    fn make_room_for(&mut self, tokens: usize, moment: Moment) -> bool {
        let (used, _) = self.context_used();
        let Some(info) = self.model.info() else {
            return false;
        };
        let chat = &mut self.chats[self.current];
        let left = tidy(&mut chat.messages, used + tokens, info.context_tokens, moment);
        if let Some(left) = left {
            chat.context = Some(Counted::new(left.saturating_sub(tokens), &chat.messages));
        }
        left.is_some()
    }
}

/// How many messages from the start are old. The last question and its answer are not, and
/// between tools the last two rounds.
fn old_messages(messages: &[Message], moment: Moment) -> usize {
    match moment {
        Moment::AfterAnswer | Moment::Asked => messages.iter().rposition(|message| message.from_user).unwrap_or(0),
        Moment::BetweenTools { .. } => messages.len().saturating_sub(2),
        Moment::BeforeQuestion => messages.len(),
    }
}

/// Measured on this chat, because code and other languages differ a lot from English.
fn tokens_per_letter(messages: &[Message], context: usize) -> f32 {
    let letters: usize = messages.iter().map(letters).sum();
    (context as f32 / letters.max(1) as f32).clamp(0.15, 0.5)
}

/// The line for the user, about what has just been hidden.
fn describe(messages: &[Message], hidden: &[Hidden]) -> String {
    let pairs = || messages.iter().zip(hidden);
    let mut names: Vec<String> = pairs()
        .filter(|(message, hidden)| hidden.results && !message.hidden.results)
        .flat_map(|(message, _)| &message.tools)
        .filter(|activity| is_long(&activity.result))
        .map(|activity| activity.label())
        .collect();
    let thoughts =
        pairs().filter(|(message, hidden)| hidden.thoughts && !message.hidden.thoughts).count();
    let mut gone = Vec::new();
    if !names.is_empty() {
        let more = names.len().saturating_sub(MOST_NAMES);
        names.truncate(MOST_NAMES);
        let more = if more > 0 { format!(" and {more} more") } else { String::new() };
        gone.push(format!("the results of “{}”{more}", names.join("”, “")));
    }
    if thoughts > 0 {
        gone.push("older thoughts".to_owned());
    }
    format!("Made room. The model no longer reads {}. You still see everything.", gone.join(", and "))
}

#[cfg(test)]
mod tests;
