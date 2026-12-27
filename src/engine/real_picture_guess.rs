//! The speed and the answers of a chat with a picture that goes on with text and code. Run it with
//! and without `STRATA_PICTURE_GUESS=0`, and with `"temp": 0` in `anvillm-model.json`, to compare
//! the answers. It needs what `real_picture_limits.rs` needs.

use super::real_limits::{ask, line, ready, send, STORY};
use super::real_picture_limits::{folder_with_pictures, with_picture};
use super::{chosen, Connection};
use crate::effort::Effort;
use crate::transcript::Message;

#[test]
#[ignore = "needs the model and the graphics card"]
fn real_picture_guess() {
    let folder = folder_with_pictures();
    let mut model = Connection::open(chosen());
    ready(&model);
    let off = Effort::Off;
    let mut chat = Vec::new();
    line("text", &ask(&mut model, &mut chat, STORY, off));

    let mut chat = Vec::new();
    let messages = [
        with_picture(&folder, "small.png", "Quote all the text in this picture."),
        with_picture(&folder, "window.png", "What program is this? Name three buttons, and quote the last line of the answer in it."),
        Message::user("Answer with one HTML file, without tools: a page of about 80 lines that looks like this window."),
        Message::user("Change its colours to blue. Answer with the whole file, without tools."),
        Message::user("Which chats are in the list at the left of the picture? Only their names."),
        with_picture(&folder, "photo.jpg", "What is this? Two sentences."),
    ];
    for message in messages {
        let question = message.text.clone();
        let asked = send(&mut model, &mut chat, message, &folder, off).unwrap();
        line("picture", &asked);
        println!("ANSWER {question}\n{}\n", chat.last().unwrap().text.trim());
    }
    let mut chat = Vec::new();
    line("text", &ask(&mut model, &mut chat, STORY, off));
    model.close();
    let _ = std::fs::remove_dir_all(&folder);
}
