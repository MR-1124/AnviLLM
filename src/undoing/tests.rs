use super::*;
use crate::tools::Call;

/// A finished change of a file.
pub fn change(copy: &str, name: &str, undone: bool) -> Activity {
    changed(copy, name, undone, false)
}

fn changed(copy: &str, name: &str, undone: bool, made: bool) -> Activity {
    let before = if made { "null" } else { "\"1-0\"" };
    let undo = format!(
        r#"{{"copy":"{copy}","folder":"/p","name":"{name}","before":{before},"after":"2-0","undone":{undone}}}"#
    );
    let call = Call::known("edit_file", vec![("path".to_owned(), name.to_owned())]).unwrap();
    let undo = Some(serde_json::from_str(&undo).unwrap());
    Activity { state: State::Done, result: "Saved.".to_owned(), undo, ..Activity::new(Ok(call)) }
}

fn answer(tools: Vec<Activity>) -> Message {
    Message { tools, ..Message::default() }
}

fn for_model(chat: &[Message]) -> Vec<Message> {
    let mut chat = chat.to_vec();
    add_told(&mut chat);
    chat
}

#[test]
fn an_answer_lists_each_file_once() {
    let ids = [(); 4].map(|()| crate::storage::new_id());
    let mut chat = vec![
        Message::user("Go"),
        answer(vec![change(&ids[0], "a.txt", false), change(&ids[1], "b.txt", false)]),
        answer(vec![change(&ids[0], "a.txt", false), change(&ids[2], "b.txt", true)]),
        answer(vec![]),
        Message::user("More"),
        answer(vec![change(&ids[3], "a.txt", true)]),
    ];
    let labels = |chat: &[Message], at| files(chat, at).into_iter().map(|file| file.label).collect::<Vec<_>>();
    // Someone else changed b.txt in the middle, so it can be undone in two parts.
    assert_eq!(labels(&chat, 3), ["b.txt · part 1", "a.txt", "b.txt · part 2"]);
    assert_eq!(headline(&files(&chat, 3)), "2 files changed · 1 undone");
    assert_eq!(headline(&files(&chat, 5)), "a.txt changed · undone");
    chat[5].tools[0] = change("0000000000010000", "a.txt", false);
    assert!(files(&chat, 5).is_empty(), "its copy is too old");
}

#[test]
fn the_model_hears_it_once() {
    let mut chat = vec![Message::user("Go"), answer(vec![change("c", "a.txt", false), change("c", "a.txt", true)])];
    chat.push(Message::user("Now blue"));
    tell(&mut chat);
    let sent = for_model(&chat);
    assert!(sent[2].text.starts_with("[The user has undone your changes to a.txt."));
    assert!(sent[2].text.ends_with("]\n\nNow blue"));
    assert_eq!(chat[2].text, "Now blue", "the user's words stay as they are");
    chat.extend([answer(vec![]), Message::user("And?")]);
    tell(&mut chat);
    assert_eq!(for_model(&chat)[4].text, "And?");
    assert_eq!(for_model(&chat)[2].text, sent[2].text, "what the model has read stays the same");
    // Put back afterwards.
    chat[1].tools[1] = change("c", "a.txt", false);
    chat.push(Message::user("Better"));
    tell(&mut chat);
    assert!(for_model(&chat)[5].text.contains("put your changes to a.txt back"));
    // Undone and put back between two messages is nothing to tell, also when a question is sent again.
    chat.truncate(2);
    chat.push(Message { undone: vec![Told::new(change("c", "a.txt", true).undo.as_ref().unwrap())], ..Message::user("Again") });
    tell(&mut chat);
    assert!(chat[2].undone.is_empty());
}

#[test]
fn after_a_pause_it_stands_with_the_last_result() {
    let mut chat = vec![Message::user("Go"), answer(vec![changed("c", "a.txt", true, true)])];
    tell(&mut chat);
    let sent = for_model(&chat);
    assert_eq!(sent[0].text, "Go");
    assert!(sent[1].tools[0].result.starts_with("Saved.\n\n[The user has undone your work on a.txt, so that file is gone"));
}

#[test]
fn it_is_still_heard_when_the_result_made_room() {
    let mut chat = vec![Message::user("Go"), Message { source: "Wait.".to_owned(), ..answer(vec![change("c", "a.txt", true)]) }];
    tell(&mut chat);
    chat[1].tools[0].result = "x".repeat(500);
    chat[1].hidden.results = true;
    let request = |chat: &[Message]| {
        crate::engine::Request::new(&for_model(chat), std::path::Path::new(""), crate::effort::Effort::Off)
    };
    let read = request(&chat).turns.last().unwrap().text.clone();
    assert!(read.starts_with(crate::tidy::REMOVED) && read.contains("undone your changes to a.txt"), "{read}");
    // A short result stays, although it is long together with the note.
    chat[1].tools[0].result = "y".repeat(280);
    let read = request(&chat).turns.last().unwrap().text.clone();
    assert!(read.starts_with("yyy") && read.contains("undone your changes to a.txt"), "{read}");
}

#[test]
fn it_is_saved_and_its_copies_go_with_the_chat() {
    let folder = std::env::temp_dir().join(format!("anvillm-undoing-{}", crate::storage::new_id()));
    let (storage, _) = Storage::open(folder.clone()).unwrap();
    let copy = crate::storage::new_id();
    let mut chat = vec![Message::user("Go"), answer(vec![change(&copy, "a.txt", true)]), Message::user("Hi")];
    tell(&mut chat);
    let line = crate::storage::ChatLine { id: "c1".to_owned(), title: "Go".to_owned(), project: None, shared: None };
    storage.save_chat(line, &chat).unwrap();
    let back = storage.load_chat("c1").unwrap();
    assert!(back[1].tools[0].undo == chat[1].tools[0].undo && back[2].undone == chat[2].undone);
    std::fs::create_dir_all(storage.copies()).unwrap();
    let file = |copy: &str| storage.copies().join(format!("{copy}.before"));
    let other = crate::storage::new_id();
    std::fs::write(file(&copy), "x").unwrap();
    std::fs::write(file(&other), "x").unwrap();
    storage.delete_chat("c1").unwrap();
    assert!(!file(&copy).exists() && file(&other).exists());
    std::fs::remove_dir_all(folder).unwrap();
}
