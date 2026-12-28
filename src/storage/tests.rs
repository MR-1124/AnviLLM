use super::*;
use crate::files::File;
use crate::tidy::Hidden;
use crate::tools::{parse, Activity, Limit, State};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!("anvillm-test-{}", new_id())))
    }

    fn open(&self) -> (Storage, Option<List>) {
        Storage::open(self.0.clone()).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn line(id: &str) -> ChatLine {
    ChatLine { id: id.to_owned(), title: "Å title".to_owned(), project: None, shared: None }
}

#[test]
fn the_newest_save_wins_and_is_seen_at_once() {
    let folder = Folder::new();
    let (storage, _) = folder.open();
    let chat = |count: usize| vec![Message::user(&"long text ".repeat(20_000)); count];
    for count in 1..6 {
        storage.save_chat_later(line("a1"), &chat(count)).unwrap();
    }
    assert_eq!(storage.clone().load_chat("a1").unwrap().len(), 5);
    storage.save_chat_later(line("a1"), &chat(7)).unwrap();
    storage.save_chat(line("a1"), &chat(1)).unwrap();
    assert_eq!(storage.load_chat("a1").unwrap().len(), 1);
    storage.save_chat_later(line("a1"), &chat(3)).unwrap();
    storage.delete_chat("a1").unwrap();
    assert!(storage.load_chat("a1").is_err() && storage.late.wait().is_ok());

    // An error comes out with the next one.
    std::fs::create_dir(folder.0.join("chats/a2.new")).unwrap();
    storage.save_chat_later(line("a2"), &chat(1)).unwrap();
    assert!(storage.save_chat_later(line("a2"), &chat(1)).is_err());
}

#[test]
fn a_chat_comes_back_with_its_tools() {
    let source = "Hi <tool_call>\n<function=read_file>\n<parameter=path>\na.rs\n</parameter>\n\
                  </function>\n</tool_call>\n<tool_call>\n<function=nothing>\n</function>\n</tool_call>";
    let mut tools: Vec<_> = parse(source, true).calls.into_iter().map(Activity::new).collect();
    tools[0].state = State::Running;
    tools[1].state = State::Failed;
    tools[1].result = "There is no tool nothing.".to_owned();
    let message = Message { source: source.to_owned(), tools, ..Message::default() };

    let folder = Folder::new();
    let (storage, list) = folder.open();
    assert!(list.is_none(), "the first start has no list");
    storage.save_chat(line("a1"), &[Message::user("Hello"), message]).unwrap();
    let messages = storage.load_chat("a1").unwrap();
    assert!(messages[0].from_user);
    assert_eq!(messages[1].source, source);
    let tools = &messages[1].tools;
    assert_eq!(tools[0].call.as_ref().unwrap().get("path"), Some("a.rs"));
    assert_eq!(tools[0].state, State::Stopped, "nothing goes on by itself");
    assert!(tools[1].call.is_err());
}

#[test]
fn chats_survive_a_damaged_list() {
    let folder = Folder::new();
    let (storage, _) = folder.open();
    for id in ["a1", "a2"] {
        storage.save_chat(line(id), &[Message::user("Hello")]).unwrap();
    }
    std::fs::write(folder.0.join("list.json"), "{ half").unwrap();
    let list = folder.open().1.unwrap();
    let ids: Vec<_> = list.chats.iter().map(|chat| chat.id.as_str()).collect();
    assert_eq!(ids, ["a2", "a1"]);
    assert!(folder.0.join("list.broken.json").exists());
}

#[test]
fn files_of_a_newer_version_are_left_alone() {
    let folder = Folder::new();
    folder.open();
    let newer = r#"{"version": 99, "chats": []}"#;
    std::fs::write(folder.0.join("list.json"), newer).unwrap();
    assert!(Storage::open(folder.0.clone()).is_err());
    assert_eq!(std::fs::read_to_string(folder.0.join("list.json")).unwrap(), newer);
}

#[test]
fn ids_never_lead_out_of_the_folder() {
    let folder = Folder::new();
    folder.open();
    let list = r#"{"version": 1, "chats": [{"id": "../../x", "title": "t", "project": null}]}"#;
    std::fs::write(folder.0.join("list.json"), list).unwrap();
    assert!(folder.open().1.unwrap().chats.is_empty());
    assert!(is_id(&new_id()) && new_id() < new_id());
}

#[test]
fn deleting_a_chat_deletes_its_pictures_only() {
    let folder = Folder::new();
    let (storage, _) = folder.open();
    let pictures = storage.pictures();
    std::fs::create_dir_all(&pictures).unwrap();
    for file in ["a1.png", "a1.png.small", "b2.png"] {
        std::fs::write(pictures.join(file), "x").unwrap();
    }
    let picture = |name: &str| pictures::load(&pictures, name.to_owned());
    let asked = vec![picture("a1.png"), picture("../list.json")];
    let message = Message { pictures: asked, ..Message::user("Look") };
    storage.save_chat(line("c1"), &[message]).unwrap();
    storage.save_list(List::default()).unwrap();
    assert_eq!(storage.load_chat("c1").unwrap()[0].pictures.len(), 1);
    storage.delete_chat("c1").unwrap();
    assert!(!pictures.join("a1.png").exists() && !pictures.join("a1.png.small").exists());
    assert!(pictures.join("b2.png").exists() && folder.0.join("list.json").exists());
}

#[cfg(unix)]
#[test]
fn a_chat_that_stays_keeps_its_pictures() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new();
    let (storage, _) = folder.open();
    std::fs::create_dir_all(storage.pictures()).unwrap();
    std::fs::write(storage.pictures().join("a1.png"), "x").unwrap();
    let asked = Message { pictures: vec![pictures::load(&storage.pictures(), "a1.png".to_owned())], ..Message::user("Look") };
    storage.save_chat(line("c1"), &[asked]).unwrap();
    let chats = folder.0.join("chats");
    let allow = |mode| std::fs::set_permissions(&chats, std::fs::Permissions::from_mode(mode)).unwrap();
    allow(0o555);
    let deleted = storage.delete_chat("c1");
    allow(0o755);
    // Root may do everything.
    if deleted.is_err() {
        assert!(storage.load_chat("c1").is_ok() && storage.pictures().join("a1.png").exists());
    }
}

#[test]
fn added_files_and_what_was_tidied_come_back() {
    let folder = Folder::new();
    let (storage, _) = folder.open();
    let file = File { name: "a.md".to_owned(), text: "Hi".to_owned(), cut: true, ..File::default() };
    let asked = Message { files: vec![file.clone()], programs: vec!["blender".to_owned()], ..Message::user("") };
    let hidden = Hidden { results: true, thoughts: false };
    let reply = Message { hidden, tidied: "Made room.".to_owned(), ..Message::default() };
    storage.save_chat(line("c1"), &[asked, reply]).unwrap();
    let messages = storage.load_chat("c1").unwrap();
    assert_eq!(storage.texts(), [("c1".to_owned(), "a.md\n\n".to_owned())]);
    assert_eq!(messages[0].files, [file]);
    assert_eq!(messages[0].programs, ["blender"]);
    assert_eq!((messages[1].hidden, messages[1].tidied.as_str()), (hidden, "Made room."));
}

#[test]
fn a_chat_that_was_not_saved_stays_in_memory() {
    use crate::app::{build, Chat, Contents};
    let folder = Folder::new();
    let (storage, _) = folder.open();
    let app = build(parley::FontContext::new(), Contents::Examples { extra_chats: 0 });
    let app = &mut *app.borrow_mut();
    app.storage = Some(storage);
    app.projects.clear();
    app.chats = vec![Chat::new(None), Chat::new(None)];
    app.current = 0;
    app.chats[0].messages.push(Message::user("One"));
    app.save_chat();
    assert_eq!(app.save_problem, None);

    // Something is in the way of this one file, while the list can still be saved.
    let blocked = folder.0.join("chats").join(format!("{}.new", app.chats[0].id));
    std::fs::create_dir(&blocked).unwrap();
    app.chats[0].messages.push(Message::user("Two"));
    app.save_chat();
    assert!(app.save_problem.is_some());
    app.load_chat(1);
    assert_eq!(app.chats[0].messages.len(), 2);
    assert!(app.save_problem.is_some());

    std::fs::remove_dir(&blocked).unwrap();
    app.load_chat(1);
    assert!(!app.chats[0].loaded && app.save_problem.is_none());
    app.load_chat(0);
    assert_eq!(app.chats[0].messages.len(), 2);
}

#[test]
fn the_limit_for_tools_comes_back() {
    let folder = Folder::new();
    let (storage, _) = folder.open();
    assert_eq!(serde_json::from_str::<List>("{\"version\":1}").unwrap().tool_limit, None, "older files");
    storage.save_list(List { tool_limit: Some(Limit::None.name()), ..List::default() }).unwrap();
    let list = folder.open().1.unwrap();
    assert_eq!(list.tool_limit.and_then(|name| Limit::named(&name)), Some(Limit::None));
}

#[test]
fn a_list_of_a_newer_version_is_left_alone() {
    let folder = Folder::new();
    folder.open();
    // Its chats look different, so it can't be read as a list of ours.
    let list = format!(r#"{{"version": {}, "chats": {{"new": true}}}}"#, VERSION + 1);
    std::fs::write(folder.0.join("list.json"), &list).unwrap();
    let error = Storage::open(folder.0.clone()).err().unwrap();
    assert!(error.to_string().contains("newer version"), "{error}");
    assert_eq!(std::fs::read_to_string(folder.0.join("list.json")).unwrap(), list);
    // One that is only broken still makes room for a new one.
    std::fs::write(folder.0.join("list.json"), r#"{"version": 1, "chats": {"#).unwrap();
    assert!(folder.open().1.unwrap().chats.is_empty() && folder.0.join("list.broken.json").exists());
}
