//! What a click on the ring shows: how full the chat is, with what, and the speed of the last
//! answer. It is only worked out while it is open.

use std::time::Duration;

use super::actions::Action;
use super::{entry, heading, Entry};
use crate::app::App;
use crate::context::{grouped, LETTERS_IN_TOKEN};
use crate::tidy::{parts, START};
use crate::transcript::Message;
use crate::{exchange, thinking};

fn line(text: &str, value: String) -> Entry {
    Entry { hint: value.into(), ..heading(text) }
}

pub(super) fn entries(app: &App) -> Vec<Entry> {
    let mut entries = Vec::new();
    let messages = &app.chats[app.current].messages;
    if let Some(info) = app.model.info() {
        let (used, exact) = app.context_used();
        let (size, about) = (info.context_tokens, if exact { "" } else { "about " });
        let percent = |tokens: usize| format!("{}%", (tokens * 100 / size.max(1)).min(100));
        entries.push(heading("This chat"));
        entries.push(line("Used", format!("{about}{} tokens · {}", grouped(used), percent(used))));
        entries.push(line("Free", format!("{about}{}", grouped(size.saturating_sub(used)))));
        entries.push(line("Context length", grouped(size)));
        entries.push(line("Makes room at", format!("{:.0}%", START * 100.0)));
        let pieces = pieces(messages, app.instruction_letters(), used, info.pictures);
        if !pieces.is_empty() {
            entries.push(heading("What uses it (estimated)"));
            entries.extend(pieces.into_iter().map(|(name, tokens)| line(name, format!("about {}", rounded(tokens)))));
        }
    } else {
        entries.push(heading("The numbers appear once the model is loaded"));
    }
    if let Some(stats) = app.stats() {
        entries.push(heading("Last answer"));
        entries.push(line("Tokens written", format!("{} tokens", grouped(stats.written))));
        entries.push(line("Decode", speed(stats.written, stats.writing)));
        if let Some((tokens, time)) = stats.read {
            entries.push(line("Prefill", speed(tokens, time)));
        }
        if let Some(time) = stats.first_word {
            entries.push(line("Time to first token", format!("{:.1} s", time.as_secs_f32())));
        }
        let last = messages.len().saturating_sub(1);
        if let Some(time) = messages.get(last).and_then(|_| thinking::time(&messages[exchange::around(messages, last)])) {
            entries.push(line("Thinking", thinking::words(time)));
        }
    }
    entries.push(heading(""));
    entries.push(entry("Make room now", "leaves out old tool results", Action::MakeRoom));
    entries
}

fn speed(tokens: usize, time: Duration) -> String {
    format!("{:.1} tok/s", tokens as f32 / time.as_secs_f32().max(0.001))
}

/// An estimate should not look exact.
fn rounded(tokens: usize) -> String {
    let step = if tokens < 1_000 { 10 } else { 100 };
    grouped((tokens + step / 2) / step * step)
}

/// About how many tokens each kind of text takes. The model only counts all of them together, so
/// that number is shared out by letters. Pictures have no letters: when it can see them, they
/// are what the letters don't explain.
fn pieces(messages: &[Message], instructions: usize, used: usize, sees: bool) -> Vec<(&'static str, usize)> {
    let mut letters = [
        ("Instructions and tools", instructions),
        ("Your messages", 0),
        ("Files you added", 0),
        ("Answers", 0),
        ("Thoughts", 0),
        ("Tool results", 0),
    ];
    for message in messages {
        let parts = parts(message);
        letters[if message.from_user { 1 } else { 3 }].1 += parts.text;
        letters[2].1 += parts.files;
        letters[4].1 += parts.thoughts;
        letters[5].1 += parts.results;
    }
    let all: usize = letters.iter().map(|(_, letters)| letters).sum();
    let pictures = sees && messages.iter().any(|message| !message.pictures.is_empty());
    let for_text = if pictures { used.min(all / (LETTERS_IN_TOKEN + 1)) } else { used };
    let mut pieces = letters.map(|(name, letters)| (name, letters * for_text / all.max(1))).to_vec();
    if pictures {
        pieces.push(("Images", used - for_text));
    }
    pieces.retain(|&(_, tokens)| tokens >= 5);
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_is_shared_out_by_letters() {
        let answer = Message { source: "b".repeat(300), thinking: "c".repeat(100), ..Message::default() };
        let chat = [Message::user(&"a".repeat(100)), answer];
        let expected = [("Instructions and tools", 125), ("Your messages", 25), ("Answers", 75), ("Thoughts", 25)];
        assert_eq!(pieces(&chat, 500, 250, true), expected);
        assert_eq!(rounded(3_354), "3,400");
        assert_eq!(rounded(125), "130");
    }

    #[test]
    fn a_picture_is_what_the_letters_do_not_explain() {
        let picture = crate::pictures::Picture { name: "a.png".to_owned(), small: slint::Image::default() };
        let chat = [Message { pictures: vec![picture], ..Message::user(&"a".repeat(400)) }];
        assert_eq!(pieces(&chat, 0, 1_100, true), [("Your messages", 100), ("Images", 1_000)]);
        assert_eq!(pieces(&chat, 0, 100, false), [("Your messages", 100)]);
    }
}
