//! Whether a whole file that is written again is complete and right, when text from the chat is guessed too
//! ("Guess repeated text"). Also a stop in the middle of one, and going on after it.
//!
//! `real_repeat -- --ignored --nocapture`, with what `real_model.rs` needs. A model can slip by itself: when this
//! fails, run it once more with `"copy-guesses": false` in `anvillm-model.json`.

use super::real_long_edits::page;
use super::real_model::Chat;
use super::Strata;
use crate::engine::Connection;

const WISH: &str = "Write the whole file again, from the first line to the last. In drawEarth, make the size 20 instead of 12, and change nothing else. Only the code, in one block.";

/// What is between the fences.
fn code(answer: &str) -> &str {
    let inside = answer.split_once("```").and_then(|(_, rest)| rest.split_once('\n')).map_or(answer, |(_, rest)| rest);
    inside.rsplit_once("```").map_or(inside, |(code, _)| code).trim()
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn real_repeat() {
    let page = page();
    let wanted = page.replace("const size = 12;", "const size = 20;");
    let mut chat = Chat { model: Connection::open(Box::new(Strata::beside_program())), messages: Vec::new() };
    let mut wrong = Vec::new();
    for round in 1..=3 {
        chat.messages.clear();
        chat.ask(&format!("```html\n{page}```\n\n{WISH}"), |_, _| false);
        let answer = chat.messages.last().unwrap().text.clone();
        let (got, wanted): (Vec<_>, Vec<_>) = (code(&answer).lines().collect(), wanted.trim().lines().collect());
        println!("REPEAT {round}: {} of {} lines", got.len(), wanted.len());
        if let Some(line) = (0..got.len().max(wanted.len())).find(|&line| got.get(line) != wanted.get(line)) {
            wrong.push(format!("round {round}, line {}: {:?} instead of {:?}", line + 1, got.get(line), wanted.get(line)));
        }
    }
    println!("stop in the middle, then go on");
    chat.ask("Write the whole file once more, as it is now.", |answer, _| answer.source.len() > 2_000);
    chat.ask("Which size does Earth have now? Only the number.", |_, _| false);
    let after = chat.messages.last().unwrap().text.clone();
    chat.model.close();
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(after.contains("20"), "{after}");
}

#[test]
fn takes_the_code_out_of_an_answer() {
    assert_eq!(code("Here:\n```html\n<a>\n</a>\n```\nDone."), "<a>\n</a>");
    assert_eq!(code("<a>"), "<a>");
    assert_eq!(page().matches("const size = 12;").count(), 1);
}
