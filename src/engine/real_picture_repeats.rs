//! How often the real model reads a small picture right, for whichever engine is built in. One
//! answer says little, because the choice of words is another one each time. It needs what
//! `real_picture_limits.rs` needs.

use super::real_limits::{ready, send};
use super::real_picture_limits::{folder_with_pictures, with_picture};
use super::{chosen, Connection};
use crate::effort::Effort;

#[test]
#[ignore = "needs the model and the graphics card"]
fn real_picture_repeats() {
    let folder = folder_with_pictures();
    let mut model = Connection::open(chosen());
    ready(&model);
    let (mut right, mut calls, times) = (0, 0, 12);
    for time in 1..=times {
        let mut chat = Vec::new();
        let message = with_picture(&folder, "small.png", "Quote all the text in this picture.");
        send(&mut model, &mut chat, message, &folder, Effort::Off).unwrap();
        let text = chat.last().unwrap().text.trim().replace('\n', " / ");
        right += usize::from(text.contains("2913"));
        calls += usize::from(text.contains("<tool_call>"));
        println!("  {time}: {text}");
    }
    println!("LIMIT small picture: {right} of {times} right, {calls} calls of tools");
    model.close();
    let _ = std::fs::remove_dir_all(&folder);
}
