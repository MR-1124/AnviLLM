//! Chats with pictures, the same for whichever engine is built in:
//! three pictures, five questions after one, files that are no pictures, and the speed of a text
//! chat afterwards. It needs what `real_model.rs` needs, `mmproj` in `anvillm-model.json`, and a
//! screenshot of the window in `ANVILLM_TEST_PICTURE`.

use std::path::{Path, PathBuf};

use super::real_limits::{ask, line, ready, send, Asked, STORY};
use super::{chosen, Connection};
use crate::effort::Effort;
use crate::pictures;
use crate::transcript::Message;

pub(super) fn with_picture(folder: &Path, name: &str, question: &str) -> Message {
    Message { pictures: vec![pictures::load(folder, name.to_owned())], ..Message::user(question) }
}

fn show(name: &str, asked: &Asked, chat: &[Message]) {
    line(name, asked);
    println!("  context {}: {}", asked.usage.context, chat.last().unwrap().text.trim().replace('\n', " / "));
}

pub(super) fn folder_with_pictures() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("anvillm-picture-limits-{}", crate::storage::new_id()));
    std::fs::create_dir_all(&folder).unwrap();
    let screenshot = std::env::var_os("ANVILLM_TEST_PICTURE").expect("ANVILLM_TEST_PICTURE");
    std::fs::copy(&screenshot, folder.join("window.png")).unwrap();
    // The lines at the end of the answer: a small picture with text.
    image::open(&screenshot).unwrap().crop_imm(360, 610, 400, 140).save(folder.join("small.png")).unwrap();
    let photo = std::env::var_os("ANVILLM_TEST_PHOTO").expect("ANVILLM_TEST_PHOTO");
    std::fs::copy(photo, folder.join("photo.jpg")).unwrap();
    std::fs::write(folder.join("broken.png"), b"this is not a picture").unwrap();
    std::fs::write(folder.join("empty.png"), b"").unwrap();
    folder
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn real_picture_limits() {
    let folder = folder_with_pictures();
    let mut model = Connection::open(chosen());
    ready(&model);
    let off = Effort::Off;
    let mut chat = Vec::new();
    show("text before", &ask(&mut model, &mut chat, STORY, off), &[Message::user("(a story)")]);
    let look = |model: &mut Connection, chat: &mut Vec<Message>, file: &str, question: &str| {
        send(model, chat, with_picture(&folder, file, question), &folder, off)
    };

    let mut small = Vec::new();
    show("small", &look(&mut model, &mut small, "small.png", "Quote all the text in this picture.").unwrap(), &small);
    let mut photo = Vec::new();
    show("photo", &look(&mut model, &mut photo, "photo.jpg", "What is this? Two sentences.").unwrap(), &photo);
    let mut window = Vec::new();
    let question = "What program is this? Name three buttons and quote the last line of the answer in it.";
    show("window", &look(&mut model, &mut window, "window.png", question).unwrap(), &window);
    for (at, question) in [
        "Which chats are in the list at the left? Only their names.",
        "What does the text say about the temperature of the water? One sentence.",
        "Which model is chosen? One line.",
        "What was the first thing I asked you? One sentence.",
        "Write about 100 words about the mood of that story.",
    ].into_iter().enumerate() {
        let asked = send(&mut model, &mut window, Message::user(question), &folder, off).unwrap();
        show(&format!("  question {}", at + 1), &asked, &window);
    }
    // A second picture in the same chat, and one in the middle of a chat of text.
    show("second picture", &look(&mut model, &mut window, "small.png", "Is this text also in the first picture? One sentence.").unwrap(), &window);
    let text = "And what was the story about? One sentence.";
    show("in a text chat", &look(&mut model, &mut chat, "photo.jpg", "Describe this in one sentence.").unwrap(), &chat);
    show("  goes on", &ask_in(&mut model, &mut chat, text, &folder), &chat);

    for file in ["broken.png", "empty.png"] {
        let problem = look(&mut model, &mut small, file, "And this?").err().expect("it can't be read");
        println!("LIMIT {file}: {problem}");
        show("  asked again", &ask_in(&mut model, &mut small, "How many tokens did that text name? One number.", &folder), &small);
    }

    for round in 1..=2 {
        let mut chat = Vec::new();
        line(&format!("text after {round}"), &ask(&mut model, &mut chat, STORY, off));
        line("  goes on", &ask(&mut model, &mut chat, "Write another one, about a baker.", off));
    }
    model.close();
    let _ = std::fs::remove_dir_all(&folder);
}

fn ask_in(model: &mut Connection, chat: &mut Vec<Message>, question: &str, folder: &Path) -> Asked {
    send(model, chat, Message::user(question), folder, Effort::Off).unwrap()
}
