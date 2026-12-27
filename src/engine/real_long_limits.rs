//! A chat that grows past the context, the same for whichever engine is built in
//!. It needs what `real_model.rs` needs.

use super::real_limits::{ask, line, ready, send};
use super::{chosen, Connection};
use crate::effort::Effort;
use crate::transcript::Message;

/// About 15 tokens a line.
fn prices(first: usize, count: usize) -> String {
    let line = |item: usize| format!("Item {item} costs {} crowns and {} ore.\n", item * 7 % 900 + 10, item * 13 % 100);
    (first..first + count).map(line).collect()
}

fn say(model: &mut Connection, chat: &mut Vec<Message>, name: &str, question: &str) {
    let asked = ask(model, chat, question, Effort::Off);
    line(name, &asked);
    let answer: String = chat.last().unwrap().text.trim().replace('\n', " / ").chars().take(120).collect();
    println!("  context {}: {answer}", asked.usage.context);
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn real_long_limits() {
    let mut model = Connection::open(chosen());
    ready(&model);
    let mut chat = Vec::new();
    for part in 1..=5 {
        let first = part * 1000;
        let question = format!("{}\nWhat does item {} cost? One sentence.", prices(first, 290), first + 3);
        say(&mut model, &mut chat, &format!("part {part}"), &question);
    }
    say(&mut model, &mut chat, "write at 24,000", "Write about 250 words about the sea.");
    say(&mut model, &mut chat, "write again", "Write about 250 words about mountains.");
    // From here on it no longer fits.
    for part in 6..=7 {
        let first = part * 1000;
        let question = format!("{}\nWhat does item {} cost? One sentence.", prices(first, 290), first + 3);
        say(&mut model, &mut chat, &format!("part {part}"), &question);
    }
    for (at, question) in [
        "What does item 7100 cost? One sentence.",
        "And item 7200? One sentence.",
        "Name one river in France. One word.",
        "What does item 7010 cost? One sentence.",
        "Write about 100 words about rain.",
    ].into_iter().enumerate() {
        say(&mut model, &mut chat, &format!("question {}", at + 1), question);
    }

    let huge = format!("The first word is Zebra.\n{}\nWhat is the first word I wrote? One word.", prices(10_000, 2_700));
    match send(&mut model, &mut Vec::new(), Message::user(&huge), std::path::Path::new(""), Effort::Off) {
        Ok(asked) => line("40,000 tokens", &asked),
        Err(problem) => println!("LIMIT 40,000 tokens: {problem}"),
    }
    say(&mut model, &mut Vec::new(), "new chat", "Name one river in France. One word.");
    model.close();
}
