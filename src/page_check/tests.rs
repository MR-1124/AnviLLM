use std::path::Path;

use super::*;
use crate::effort::Effort;
use crate::engine::{Request, Role};
use crate::tools::{Activity, Call, Change, Line, State as CallState};
use crate::transcript::{holds_files, Transcript};

fn done(tool: &str, path: &str) -> Activity {
    let call = Call::known(tool, vec![("path".to_owned(), path.to_owned())]).unwrap();
    Activity { state: CallState::Done, ..Activity::new(Ok(call)) }
}

fn used(tools: Vec<Activity>) -> Message {
    Message { tools, ..Message::default() }
}

fn checked(check: Check) -> Message {
    Message { check: Some(check), ..Message::default() }
}

fn errors() -> Result<Seen, Problem> {
    Ok(Seen { errors: vec!["start is not defined (game.html, line 3)".to_owned()], ..Seen::default() })
}

fn picture() -> Result<Seen, Problem> {
    Ok(Seen { picture: Some(vec![1]), ..Seen::default() })
}

#[test]
fn only_a_changed_page_is_looked_at_and_only_once() {
    let mut chat = vec![Message::user("Make a game"), used(vec![done("write_file", "a/game.html")]), used(vec![])];
    assert_eq!(which::to_check(&chat), Some(("a/game.html".to_owned(), 0)));
    chat.push(checked(words::judge("game.html", &errors(), true, &History::default())));
    assert_eq!(which::to_check(&chat), None, "nothing is new");
    chat.push(used(vec![done("edit_file", "a/game.html")]));
    assert_eq!(which::to_check(&chat), Some(("a/game.html".to_owned(), 1)));
    // The next answer counts for itself, and a style file belongs to the page from before.
    chat.extend([Message::user("Red, please"), used(vec![done("read_file", "a/game.html")])]);
    assert_eq!(which::to_check(&chat), None);
    chat.push(used(vec![done("edit_file", "a/style.css")]));
    assert_eq!(which::to_check(&chat), Some(("a/game.html".to_owned(), 0)));
}

#[test]
fn the_page_that_is_shown_counts_most() {
    let calls = vec![done("write_file", "index.html"), done("write_file", "about.html"), done("open_file", "index.html")];
    let page = |calls: Vec<Activity>| which::to_check(&[Message::user("A site"), used(calls)]).map(|(page, _)| page);
    assert_eq!(page(calls[..2].to_vec()).as_deref(), Some("about.html"));
    assert_eq!(page(calls).as_deref(), Some("index.html"));
    assert_eq!(page(vec![done("write_file", "notes.txt")]), None);
    assert_eq!(page(vec![done("open_file", "index.html")]), None);
    let failed = Activity { state: CallState::Failed, ..done("write_file", "index.html") };
    assert_eq!(page(vec![failed]), None);
    assert_eq!(which::to_check(&[]), None);
}

#[test]
fn errors_go_to_the_model_and_the_last_look_only_to_the_user() {
    let check = words::judge("game.html", &errors(), true, &History::default());
    assert_eq!((check.label.as_str(), check.state), ("Found 1 error in game.html", State::Bad));
    assert!(check.for_model.contains("- start is not defined (game.html, line 3)"));
    assert!(check.for_model.contains("not a message from the user"));
    let check = words::judge("game.html", &errors(), false, &History::default());
    assert_eq!((check.label.as_str(), check.for_model.as_str()), ("game.html still has 1 error", ""));
    let check = words::judge("game.html", &picture(), true, &History::default());
    assert!(check.state == State::Good && check.for_model.contains("The picture shows it"));
    // A model that can't see gets no picture, and has nothing to do.
    let check = words::judge("game.html", &Ok(Seen::default()), true, &History::default());
    assert_eq!((check.label.as_str(), check.for_model.as_str()), ("Checked game.html, no errors", ""));
}

#[test]
fn what_cannot_be_judged_is_not_blamed_on_the_page() {
    let missed = Seen { missed: vec!["https://a.b/x.js".to_owned()], ..errors().unwrap() };
    let large = Seen { too_large: vec!["film.mp4".to_owned()], ..errors().unwrap() };
    assert!(words::judge("game.html", &Ok(large.clone()), true, &History::default()).details.ends_with("film.mp4"));
    let cases = [Ok(missed), Ok(large), Ok(Seen { no_3d: true, ..Seen::default() }), Err(Problem::Slow("a picture".to_owned())), Err(Problem::Other("it is gone".to_owned()))];
    for seen in cases {
        let check = words::judge("game.html", &seen, true, &History::default());
        assert!(check.state == State::Unknown && check.for_model.is_empty(), "{check:?}");
        assert!(check.label.starts_with("Could not check game.html: "), "{check:?}");
    }
}

#[test]
fn the_model_hears_it_after_its_answer_and_never_what_is_empty() {
    let mut chat = vec![Message::user("A game"), Message { text: "Done.".to_owned(), ..Message::default() }];
    chat.push(checked(words::judge("game.html", &errors(), true, &History::default())));
    chat.push(Message { text: "Repaired.".to_owned(), ..Message::default() });
    chat.push(checked(words::judge("game.html", &errors(), false, &History::default())));
    chat.push(checked(words::looking("game.html")));
    let turns = Request::new(&chat, Path::new("pictures"), Effort::default()).turns;
    let roles: Vec<_> = turns.iter().map(|turn| turn.role).collect();
    assert_eq!(roles, [Role::User, Role::Assistant, Role::User, Role::Assistant]);
}

#[test]
fn a_picture_of_its_own_page_does_not_make_tools_ask_again() {
    let picture = pictures::Picture { name: "a.png".to_owned(), small: slint::Image::default() };
    let own = Message { pictures: vec![picture.clone()], ..checked(Check::default()) };
    assert!(!holds_files(&[Message::user("a"), own]));
    assert!(holds_files(&[Message { pictures: vec![picture], ..Message::user("a") }]));
}

#[test]
fn a_check_that_was_cut_off_does_not_look_busy_forever() {
    let saved = serde_json::to_string(&words::looking("a.html")).unwrap();
    let check = ended(serde_json::from_str(&saved).unwrap());
    assert_eq!((check.label.as_str(), check.state), ("Checking a.html was stopped", State::Unknown));
    let good = words::judge("a.html", &picture(), true, &History::default());
    assert_eq!(ended(good.clone()), good);
}

#[test]
fn the_line_opens_what_was_found() {
    let chat = [Message::user("A game"), checked(words::judge("game.html", &errors(), true, &History::default()))];
    let mut transcript = Transcript::new(parley::FontContext::new());
    transcript.update(&chat, false);
    let height = transcript.height();
    let Some(crate::transcript::Action::Fold(place)) = transcript.action(1, 0) else { panic!("nothing to open") };
    transcript.fold(place);
    transcript.update(&chat, false);
    assert!(transcript.height() > height + 20.0);
}

fn edit(lines: std::ops::Range<usize>, text: &str) -> Message {
    let line = |number| Line { change: Change::Added, number: Some(number), text: format!("  {text}") };
    used(vec![Activity { changes: lines.map(line).collect(), ..done("edit_file", "a/bell.html") }])
}

fn nan(line: usize) -> Result<Seen, Problem> {
    let error = format!("Computed radius is NaN. (bell.html, line {line}) It is a LatheGeometry, and {line} of its 99 position values are NaN.");
    Ok(Seen { errors: vec![error], ..Seen::default() })
}

#[test]
fn an_error_that_comes_back_points_at_the_change_before_it() {
    let mut chat = vec![Message::user("A rounder bell"), edit(12..13, "x = Math.pow(1 - (t - 0.70) / 0.30, 0.6)")];
    let check = |chat: &[Message], seen, asks| words::judge("bell.html", &seen, asks, &History::new(chat));
    let found = check(&chat, nan(21), true);
    assert_eq!(found.label, "Found 1 error in bell.html");
    assert!(found.for_model.contains("last change, line 12 of bell.html:\n    x = Math.pow("), "{}", found.for_model);
    assert!(found.for_model.contains("Math.max(0, ...)") && !found.for_model.contains("same error"));

    chat.extend([checked(found), edit(30..33, "bell.scale.set(1, 1, 1)"), checked(words::looking("bell.html"))]);
    let again = check(&chat, nan(24), true);
    assert_eq!(again.label, "bell.html still has the same error after a fix");
    assert!(again.for_model.contains("It changed lines 30 to 32 of bell.html"), "{}", again.for_model);
    assert!(again.for_model.contains("first seen, then at line 12 of bell.html"), "{}", again.for_model);
    let other = check(&chat, errors(), true);
    assert!(other.label == "Found 1 error in bell.html" && !other.for_model.contains("same error"));

    chat.pop();
    chat.extend([checked(again), edit(12..13, "x = 1")]);
    let last = check(&chat, nan(24), false);
    assert_eq!((last.label.as_str(), last.for_model.as_str()), ("bell.html still has the same error after 2 fixes", ""));
    // What was in the answer before is another matter.
    chat.push(Message::user("Now blue"));
    assert_eq!(check(&chat, nan(24), true).label, "Found 1 error in bell.html");
}

#[test]
fn a_new_page_is_no_suspect() {
    let chat = [Message::user("A bell"), edit(1..200, "text")];
    assert!(!words::judge("bell.html", &errors(), true, &History::new(&chat)).for_model.contains("last change"));
}
