//! The emoji on the user's message. The model can put it there with its tool. Real models rather
//! start their answer with one, so that counts as well. Only what is shown changes: the saved
//! text and what the model reads stay as they were written.
//!
//! Now and then a model writes the call itself as text: "react" on a line and the emoji on the
//! next. Those two lines are never part of the answer.

use super::Message;
use crate::tools::{self, State};

/// How an answer starts.
#[derive(PartialEq, Debug)]
pub(super) enum Start<'a> {
    Text,
    /// Too early to say, so nothing is shown yet.
    Unknown,
    /// One emoji, and the text without it.
    Emoji(&'a str, &'a str),
}

/// The emoji for a question, found in its answer.
pub(super) fn reaction_to(answer: &[Message], writing: bool) -> Option<String> {
    if let Some(emoji) = from_tool(answer) {
        return Some(emoji.to_owned());
    }
    let first = answer.iter().take_while(|message| !message.from_user).find(|message| !message.text.is_empty())?;
    match start_of(&first.text, writing) {
        Start::Emoji(emoji, _) => Some(emoji.to_owned()),
        _ => None,
    }
}

pub(super) fn from_tool(answer: &[Message]) -> Option<&str> {
    let answer = answer.iter().take_while(|message| !message.from_user);
    let mut calls = answer.flat_map(|message| &message.tools);
    calls.find(|call| call.state == State::Done && call.reaction().is_some())?.reaction()
}

pub(super) fn start_of(text: &str, writing: bool) -> Start<'_> {
    let text = text.trim_start();
    match written_call(text, writing) {
        Start::Text => {}
        call => return call,
    }
    let end = emoji_length(text);
    let (emoji, rest) = text.split_at(end);
    let rest = rest.trim_start();
    match (emoji.is_empty(), rest.chars().next()) {
        (true, _) => Start::Text,
        // An answer that is only an emoji stays an answer.
        (_, None) => if writing { Start::Unknown } else { Start::Text },
        (_, Some(next)) if is_sign(next) || is_face(next) => Start::Text,
        _ => Start::Emoji(emoji, rest),
    }
}

/// The call of the tool as plain text: its name alone on the first line, and one emoji alone on
/// the next. Anything else, such as an answer about the React library, is text.
fn written_call(text: &str, writing: bool) -> Start<'_> {
    let Some(rest) = text.strip_prefix(tools::REACT) else {
        let begun = writing && !text.is_empty() && tools::REACT.starts_with(text);
        return if begun { Start::Unknown } else { Start::Text };
    };
    let (name_end, rest) = rest.split_once('\n').unwrap_or((rest, ""));
    if !name_end.trim().is_empty() {
        return Start::Text;
    }
    let rest = rest.trim_start();
    let (line, after) = rest.split_once('\n').unwrap_or((rest, ""));
    let emoji = line.trim_end();
    if emoji.is_empty() {
        return if writing { Start::Unknown } else { Start::Text };
    }
    // One emoji can be several characters.
    let alone = emoji.chars().count() <= 10 && !emoji.chars().any(|c| c.is_ascii() || c.is_alphanumeric());
    if !is_emoji(emoji) || !alone {
        return Start::Text;
    }
    // More may follow on the same line.
    if writing && line.len() == rest.len() {
        return Start::Unknown;
    }
    Start::Emoji(emoji, after.trim_start())
}

/// The text of an answer without such a written call, for copying.
pub fn without_call(text: &str) -> &str {
    match written_call(text.trim_start(), false) {
        Start::Emoji(_, rest) => rest,
        _ => text,
    }
}

/// Faces, hands, hearts and things. Not signs such as a warning or a check mark, which belong
/// to the text after them.
fn is_face(letter: char) -> bool {
    matches!(letter, '\u{1F300}'..='\u{1F6A7}' | '\u{1F6A9}'..='\u{1F6FF}' | '\u{1F900}'..='\u{1FAFF}'
        | '\u{2764}' | '\u{2728}' | '\u{263A}')
}

/// Drawn by the emoji font.
pub(super) fn is_emoji(text: &str) -> bool {
    text.chars().next().is_some_and(|letter| is_face(letter) || is_sign(letter))
}

fn is_sign(letter: char) -> bool {
    matches!(letter, '\u{2600}'..='\u{27BF}' | '\u{1F1E6}'..='\u{1F1FF}' | '\u{1F6A8}' | '\u{1F7E0}'..='\u{1F7EB}')
}

/// Bytes of the emoji at the start, with its skin tone and the parts that are joined to it.
fn emoji_length(text: &str) -> usize {
    let mut end = 0;
    let mut joined = true;
    for letter in text.chars() {
        let belongs = match letter {
            '\u{200D}' => end > 0,
            '\u{FE0F}' | '\u{1F3FB}'..='\u{1F3FF}' => end > 0,
            letter => joined && (is_face(letter) || end > 0),
        };
        if !belongs {
            break;
        }
        joined = letter == '\u{200D}';
        end += letter.len_utf8();
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_emoji_before_the_text_is_a_reaction() {
        assert_eq!(start_of("😄 Let me know!", false), Start::Emoji("😄", "Let me know!"));
        assert_eq!(start_of("👍🏽 Ready", false), Start::Emoji("👍🏽", "Ready"));
        assert_eq!(start_of("❤️\n\nThanks", false), Start::Emoji("❤️", "Thanks"));
        assert_eq!(start_of("👩‍💻 Nice", false), Start::Emoji("👩‍💻", "Nice"));
    }

    #[test]
    fn everything_else_stays_in_the_text() {
        for text in ["", "Hi 😄", "😄", "😄😄 ha", "🎉 🎂 Hurray", "⚠️ Careful", "✅ Done", "🚨 Stop", "- 😄 a", "1. a", "`😄`"] {
            assert_eq!(start_of(text, false), Start::Text, "{text}");
        }
    }

    #[test]
    fn a_call_written_as_text_is_a_reaction() {
        let answer = "react\n\n🌊\n\nGlad it's working!";
        assert_eq!(start_of(answer, false), Start::Emoji("🌊", "Glad it's working!"));
        assert_eq!(start_of("react\n🌊", false), Start::Emoji("🌊", ""));
        assert_eq!(start_of("react \r\n✅\r\nDone", false), Start::Emoji("✅", "Done"));
        assert_eq!(without_call(answer), "Glad it's working!");
        assert_eq!(without_call("🌊 Hi"), "🌊 Hi");
        // Nothing of it shows while it is being written.
        let shown = |end: usize| start_of(&answer[..end], true);
        for end in (1..answer.len()).filter(|&end| answer.is_char_boundary(end)) {
            let expected = if end > answer.find('🌊').unwrap() + 4 {
                Start::Emoji("🌊", answer[..end].split_once("🌊").unwrap().1.trim_start())
            } else {
                Start::Unknown
            };
            assert_eq!(shown(end), expected, "{}", &answer[..end]);
        }
    }

    #[test]
    fn an_answer_about_react_stays() {
        let answers = [
            "react", "react is a library", "React\n🌊\nHi", "react\n\nIt draws the page.", "reacting\n🌊\nHi",
            "react\n🌊 waves\nHi", "react\n🌊🎉🎂🌊🎉🎂🌊🎉🎂🌊🎉\nHi", "react\n- one", "react-dom\n🌊", "re",
        ];
        for text in answers {
            assert_eq!(start_of(text, false), Start::Text, "{text}");
        }
        assert_eq!(start_of("react is", true), Start::Text);
        assert_eq!(start_of("react\nIt", true), Start::Text);
        assert_eq!(start_of("rea", true), Start::Unknown);
        assert_eq!(start_of("read", true), Start::Text);
    }

    #[test]
    fn waits_while_it_is_not_clear() {
        assert_eq!(start_of("😄", true), Start::Unknown);
        assert_eq!(start_of("😄 ", true), Start::Unknown);
        assert_eq!(start_of("Hi", true), Start::Text);
    }
}
