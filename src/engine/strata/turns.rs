//! The chat as the engine wants it, with the model's own exact answers where they are known.

use std::path::Path;

use anvillm_engine_strata::{Exact, PictureId, Role, Turn};
use anyhow::Result;

use crate::engine;

type Add<'a> = &'a mut dyn FnMut(&Path) -> Result<PictureId>;

#[derive(Default)]
pub struct Conversation {
    /// What the window sent last, turn by turn beside `turns`.
    seen: Vec<engine::Turn>,
    turns: Vec<Turn>,
    /// The last answer, until the window sends it back as part of the chat.
    answer: Option<Turn>,
}

impl Conversation {
    /// `add` gives a picture to the engine.
    pub fn take_up(&mut self, turns: &[engine::Turn], add: Add) -> Result<()> {
        let same = self.seen.iter().zip(turns).take_while(|(old, new)| old == new).count();
        let answer = self.answer.take().filter(|_| same == self.seen.len());
        self.seen.truncate(same);
        self.turns.truncate(same);
        if let (Some(answer), Some(turn)) = (answer, turns.get(same)) {
            if is_shown_as(&answer, turn) {
                self.turns.push(answer);
            }
        }
        // Each on its own, so both lists still fit together after a problem.
        self.seen.extend_from_slice(&turns[same..self.turns.len()]);
        for turn in &turns[self.turns.len()..] {
            self.turns.push(convert(turn, add)?);
            self.seen.push(turn.clone());
        }
        Ok(())
    }

    /// For what the engine has to leave out for good.
    pub fn turns_mut(&mut self) -> &mut [Turn] {
        &mut self.turns
    }

    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }

    /// `text` is the answer as it was written, with its thoughts. `closed_thoughts` is true when
    /// the answer stopped inside its thoughts and their end was added to `tokens`.
    pub fn keep(&mut self, thinking: bool, text: &str, tokens: Vec<u32>, closed_thoughts: bool) {
        let (thoughts, rest) = match (thinking, text.split_once("</think>")) {
            (true, Some((thoughts, rest))) => (thoughts, rest),
            (true, None) => (text, ""),
            (false, _) => ("", text),
        };
        // An answer that stopped in its thoughts without their end is no whole turn.
        let whole = !thinking || text.contains("</think>") || closed_thoughts;
        self.answer = whole.then(|| Turn {
            thoughts: thoughts.to_owned(),
            exact: Some(Exact { thinking, tokens }),
            ..Turn::new(Role::Assistant, rest)
        });
    }
}

fn is_shown_as(answer: &Turn, turn: &engine::Turn) -> bool {
    let letters = |text: &str| text.split_whitespace().collect::<String>();
    let (text, shown) = (letters(&answer.text), letters(&turn.text));
    let thinking = letters(&answer.thoughts);
    let shown_thinking = letters(&turn.thinking);
    let Some(unseen) = text.strip_prefix(&shown) else { return false };
    turn.role == engine::Role::Assistant
        && !unseen.contains("<tool_call>")
        && (thinking == shown_thinking || shown.is_empty() && thinking.starts_with(&shown_thinking))
}

fn convert(turn: &engine::Turn, add: Add) -> Result<Turn> {
    let role = match turn.role {
        engine::Role::User => Role::User,
        engine::Role::Assistant => Role::Assistant,
        engine::Role::Tool => Role::Tool,
    };
    let (there, gone): (Vec<_>, Vec<_>) = turn.pictures.iter().partition(|picture| picture.exists());
    let pictures = there.into_iter().map(|picture| add(picture)).collect::<Result<_>>()?;
    let text = match gone.len() {
        0 => turn.text.clone(),
        count => format!("[{count} picture(s) that no longer exist. Don't guess what they show.]\n\n{}", turn.text).trim_end().to_owned(),
    };
    Ok(Turn { thoughts: turn.thinking.clone(), pictures, ..Turn::new(role, &text) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Role::{Assistant, User};

    fn turn(role: engine::Role, thinking: &str, text: &str) -> engine::Turn {
        engine::Turn { role, text: text.to_owned(), thinking: thinking.to_owned(), pictures: Vec::new() }
    }

    fn answer(thinking: &str, text: &str) -> Turn {
        Turn {
            thoughts: thinking.to_owned(),
            exact: Some(Exact { thinking: true, tokens: vec![1, 2] }),
            ..Turn::new(Role::Assistant, text)
        }
    }

    fn take_up(conversation: &mut Conversation, turns: &[engine::Turn]) {
        conversation.take_up(turns, &mut |_| Ok(7)).unwrap();
    }

    /// Whether the exact answer is used when the window shows it like this.
    fn exact(answer: Turn, shown: engine::Turn) -> bool {
        let mut conversation = Conversation::default();
        take_up(&mut conversation, &[turn(User, "", "Hi")]);
        conversation.answer = Some(answer);
        take_up(&mut conversation, &[turn(User, "", "Hi"), shown, turn(User, "", "More")]);
        assert_eq!(conversation.turns.len(), 3);
        assert_eq!(conversation.turns[2].text, "More");
        conversation.turns[1].exact.is_some()
    }

    #[test]
    fn uses_the_exact_answer_only_if_it_is_the_same() {
        assert!(exact(answer("Hm.\n", "Hello  there "), turn(Assistant, "Hm.", "Hello  there")));
        assert!(!exact(answer("", "Hello"), turn(Assistant, "", "Good day")));
        // The window has hidden the thoughts to make room.
        assert!(!exact(answer("Hm.", "Hello"), turn(Assistant, "", "Hello")));
    }

    #[test]
    fn pictures_go_with_their_message() {
        let picture = std::env::current_exe().unwrap();
        let look = engine::Turn { pictures: vec![picture, "gone.png".into()], ..turn(User, "", "Look") };
        let mut conversation = Conversation::default();
        take_up(&mut conversation, &[look]);
        assert_eq!(conversation.turns[0].pictures, [7]);
        assert_eq!(conversation.turns[0].text, "[1 picture(s) that no longer exist. Don't guess what they show.]\n\nLook");
    }

    #[test]
    fn a_picture_that_cannot_be_read_leaves_the_chat_usable() {
        let look = engine::Turn { pictures: vec![std::env::current_exe().unwrap()], ..turn(User, "", "Look") };
        let mut conversation = Conversation::default();
        let chat = [turn(User, "", "Hi"), look];
        assert!(conversation.take_up(&chat, &mut |_| anyhow::bail!("broken")).is_err());
        assert_eq!((conversation.seen.len(), conversation.turns.len()), (1, 1));
        take_up(&mut conversation, &chat[..1]);
        assert_eq!(conversation.turns.len(), 1);
    }

    #[test]
    fn a_stopped_answer_may_have_a_few_words_more() {
        assert!(exact(answer("Hm.", "Hello there"), turn(Assistant, "Hm.", "Hello th")));
        assert!(exact(answer("Hm. Well", ""), turn(Assistant, "Hm.", "")));
        let cut = "Wait. <tool_call>\n<function=write_file>";
        assert!(!exact(answer("", cut), turn(Assistant, "", "Wait.")));
        // A finished call is shown whole.
        assert!(exact(answer("", cut), turn(Assistant, "", cut)));
    }

    #[test]
    fn a_stopped_question_does_not_lose_the_answers_before_it() {
        let mut chat = vec![turn(User, "", "Hi")];
        let mut conversation = Conversation::default();
        take_up(&mut conversation, &chat);
        conversation.answer = Some(answer("", "Hello"));
        chat.extend([turn(Assistant, "", "Hello"), turn(User, "", "A long one")]);
        take_up(&mut conversation, &chat);
        chat.push(turn(User, "", "Another"));
        take_up(&mut conversation, &chat);
        assert_eq!(conversation.turns.len(), 4);
        assert!(conversation.turns[1].exact.is_some());

        // Another chat that began the same way.
        take_up(&mut conversation, &[turn(User, "", "Hi"), turn(Assistant, "", "Hey")]);
        assert_eq!(conversation.turns.len(), 2);
        assert_eq!(conversation.turns[1].text, "Hey");
        assert!(conversation.turns[1].exact.is_none());
    }
}
