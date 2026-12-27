//! One question whose own rounds of tools fill the chat. The engine would leave out whole rounds,
//! one more each time, and read everything again each time (`engine/strata/fit.rs`). So here room is
//! made before that, and only old results go: the model still knows every step it took.

use super::letters;
use crate::context::LETTERS_IN_TOKEN;
use crate::transcript::Message;

/// The engine begins to leave out at 75 %.
pub const START: f32 = 0.70;

/// Where the last question stands, when at least half of the context is its own work.
pub fn question(messages: &[Message], size: usize) -> Option<usize> {
    let question = messages.iter().rposition(|message| message.from_user)?;
    let own: usize = messages[question..].iter().map(letters).sum();
    (own / (LETTERS_IN_TOKEN + 1) >= size / 2).then_some(question)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tidy::{tidy, Hidden, Moment};
    use crate::tools::{Activity, Call, State};

    const SIZE: usize = 10_000;
    const ON: Moment = Moment::BetweenTools { early: true };
    const OFF: Moment = Moment::BetweenTools { early: false };

    fn round(result: usize) -> Message {
        let call = Call::known("read_file", vec![("path".to_owned(), "a.rs".to_owned())]).unwrap();
        let mut activity = Activity::new(Ok(call));
        (activity.state, activity.result) = (State::Done, "r".repeat(result));
        Message { tools: vec![activity], ..Message::default() }
    }

    fn hidden(chat: &[Message]) -> Vec<usize> {
        (0..chat.len()).filter(|&at| chat[at].hidden != Hidden::default()).collect()
    }

    #[test]
    fn a_long_task_makes_room_early_and_only_in_itself() {
        let mut chat = vec![Message::user("old"), round(4_000), Message::user("a long task")];
        chat.extend((0..7).map(|_| round(4_000)));
        assert_eq!(tidy(&mut chat, 8_400, SIZE, OFF), None, "as before when the switch is off");
        assert_eq!(tidy(&mut chat, 6_900, SIZE, ON), None);
        let left = tidy(&mut chat, 7_100, SIZE, ON).unwrap();
        assert_eq!(hidden(&chat), [3, 4, 5], "the older exchange has nothing to do with it");
        assert!((4_000..4_600).contains(&left), "{left}");
    }

    #[test]
    fn a_chat_of_many_questions_waits_as_before() {
        let mut chat: Vec<_> = (0..7).flat_map(|_| [Message::user("q"), round(4_000)]).collect();
        assert_eq!(tidy(&mut chat, 8_400, SIZE, ON), None);
        assert!(tidy(&mut chat, 8_600, SIZE, ON).is_some());
        assert_eq!(hidden(&chat)[0], 1);
    }
}
