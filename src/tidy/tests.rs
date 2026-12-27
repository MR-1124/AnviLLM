use super::*;
use crate::tools::{Activity, Call, State};

const SIZE: usize = 10_000;

fn answer(thinking: usize, result: usize) -> Message {
    let call = Call::known("read_file", vec![("path".to_owned(), "a.rs".to_owned())]).unwrap();
    let mut activity = Activity::new(Ok(call));
    activity.state = State::Done;
    activity.result = "r".repeat(result);
    Message { thinking: "t".repeat(thinking), tools: vec![activity], ..Message::default() }
}

/// Four letters for each token.
fn context(messages: &[Message]) -> usize {
    messages.iter().map(letters).sum::<usize>() / 4
}

#[test]
fn old_results_go_first_and_only_as_many_as_needed() {
    let mut chat = Vec::new();
    for _ in 0..4 {
        chat.extend([Message::user("question"), answer(2_000, 6_000)]);
    }
    assert_eq!(tidy(&mut chat, 7_400, SIZE, Moment::AfterAnswer), None);
    let used = context(&chat);
    let left = tidy(&mut chat, used, SIZE, Moment::AfterAnswer).unwrap();
    let results: Vec<_> = chat.iter().map(|message| message.hidden.results).collect();
    assert_eq!(results, [false, true, false, true, false, true, false, false]);
    assert!(chat.iter().all(|message| !message.hidden.thoughts));
    assert!(left <= 4_500 && left.abs_diff(context(&chat)) < 200, "{left}");
    let line = &chat.last().unwrap().tidied;
    assert!(line.contains("“Read a.rs”") && !line.contains("thoughts"), "{line}");
    // Nothing the user sees has changed.
    assert_eq!(chat[1].tools[0].result.len(), 6_000);
}

#[test]
fn then_old_thoughts_but_never_the_last_answer() {
    let mut chat = vec![Message::user("a"), answer(20_000, 100), Message::user("b"), answer(15_000, 100)];
    let used = context(&chat);
    assert!(tidy(&mut chat, used, SIZE, Moment::AfterAnswer).is_some());
    assert_eq!(chat[1].hidden, Hidden { results: false, thoughts: true });
    assert_eq!(chat[3].hidden, Hidden::default());
    assert!(chat[3].tidied.contains("older thoughts") && !chat[3].tidied.contains("results"));
}

#[test]
fn a_long_answer_with_tools_makes_room_on_the_way() {
    let mut chat = vec![Message::user("a")];
    chat.extend((0..5).map(|_| answer(0, 7_000)));
    assert_eq!(tidy(&mut chat, 8_000, SIZE, Moment::BetweenTools { early: false }), None);
    let used = context(&chat);
    assert!(tidy(&mut chat, used, SIZE, Moment::BetweenTools { early: false }).is_some());
    let results: Vec<_> = chat.iter().map(|message| message.hidden.results).collect();
    assert_eq!(results, [false, true, true, true, false, false]);
}

#[test]
fn a_chat_that_no_longer_fits_is_tidied_before_the_question() {
    let mut chat = vec![Message::user("a"), answer(0, 40_000), Message::user("b"), answer(0, 40_000)];
    assert_eq!(tidy(&mut chat, 8_000, SIZE, Moment::BeforeQuestion), None);
    let left = tidy(&mut chat, 2 * SIZE, SIZE, Moment::BeforeQuestion);
    assert!(left.is_some_and(|left| left < SIZE / 2));
    assert!(chat[1].hidden.results && chat[3].hidden.results);
}

#[test]
fn says_once_when_nothing_is_left_to_tidy() {
    let mut chat = vec![Message::user(&"long ".repeat(8_000)), answer(0, 100)];
    assert_eq!(tidy(&mut chat, 9_500, SIZE, Moment::AfterAnswer), None);
    assert_eq!(chat[1].tidied, NO_ROOM);
    assert_eq!(chat[0].hidden, Hidden::default());
    chat.extend([Message::user("more"), answer(0, 100)]);
    assert_eq!(tidy(&mut chat, 9_600, SIZE, Moment::AfterAnswer), None);
    assert_eq!(chat[3].tidied, "");
}
