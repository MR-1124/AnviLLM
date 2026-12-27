//! The speed limits of the port: the same questions for whichever engine is
//! built in, through the connection that the window uses. `real_limits`, with what
//! `real_model.rs` needs. `ANVILLM_RUN=2` takes other parts of the texts than run 1.

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::{chosen, Connection, News, State, Usage};
use crate::effort::Effort;
use crate::transcript::Message;

pub(super) const STORY: &str = "Write a story of about 350 words about a lighthouse keeper who finds a letter.";
const CODE: &str = "Write a Rust module of about 80 lines: a cache with a size limit that drops what was used least recently, with two tests. Only the code.";

pub(super) struct Asked {
    pub first: Duration,
    pub usage: Usage,
}

pub(super) fn ask(model: &mut Connection, chat: &mut Vec<Message>, question: &str, effort: Effort) -> Asked {
    send(model, chat, Message::user(question), Path::new(""), effort).unwrap_or_else(|problem| panic!("{problem}"))
}

/// `folder` has the pictures. After a problem the question is not in the chat.
pub(super) fn send(
    model: &mut Connection,
    chat: &mut Vec<Message>,
    message: Message,
    folder: &Path,
    effort: Effort,
) -> Result<Asked, String> {
    chat.push(message);
    let begin = Instant::now();
    model.start(chat, folder, effort);
    let (mut first, mut answer) = (None, Message::default());
    loop {
        sleep(Duration::from_millis(10));
        for news in model.poll() {
            match news {
                News::Thinking(piece) => answer.thinking += &piece,
                News::Text(piece) => answer.source += &piece,
                News::Failed(problem) => {
                    chat.pop();
                    return Err(problem);
                }
                News::Done(usage) => {
                    answer.text = answer.source.clone();
                    chat.push(answer);
                    return Ok(Asked { first: first.unwrap_or_default(), usage });
                }
            }
            first.get_or_insert_with(|| begin.elapsed());
        }
    }
}

pub(super) fn line(name: &str, asked: &Asked) {
    let speed = |tokens: usize, time: Duration| tokens as f64 / time.as_secs_f64().max(0.001);
    let (read, reading) = asked.usage.read.unwrap_or_default();
    println!(
        "LIMIT {name:<18} prefill {read:>6} tokens {:>6.1} tok/s | decode {:>4} tokens {:>5.1} tok/s | first letter {:.1} s",
        speed(read, reading),
        asked.usage.written,
        speed(asked.usage.written, asked.usage.writing),
        asked.first.as_secs_f64(),
    );
}

pub(super) fn ready(model: &Connection) {
    loop {
        match model.state() {
            State::Loading(_) => sleep(Duration::from_millis(20)),
            State::Ready(_) => return,
            State::Failed(problem) => panic!("{problem}"),
            State::Unloading | State::Unloaded => unreachable!("nobody unloads it"),
        }
    }
}

/// English text that lies in the project, another part of it for every run.
fn text(letters: usize) -> String {
    let run: usize = std::env::var("ANVILLM_RUN").ok().and_then(|run| run.parse().ok()).unwrap_or(1);
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("engine-strata/vendor/rusting_strata/docs");
    let all: String = ["USAGE.md", "MODELS.md", "BENCHMARKS.md", "HOSTING.md"]
        .map(|name| std::fs::read_to_string(docs.join(name)).unwrap())
        .concat();
    all.chars().cycle().skip(run * 9_000 + letters).take(letters).collect()
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn real_limits_speed() {
    let mut model = Connection::open(chosen());
    ready(&model);
    let board = model.experts();
    // Does not count: the first answers find a cold card and cold files.
    ask(&mut model, &mut Vec::new(), "Write about 200 words about bread.", Effort::Off);

    for (name, question) in [("story", STORY), ("code", CODE)] {
        for brain in [false, true] {
            board.set_requested(brain);
            // The board keeps few steps, and nobody draws them here.
            let asked = ask(&mut model, &mut Vec::new(), question, Effort::Off);
            line(&format!("{name}{}", if brain { ", brain" } else { "" }), &asked);
            board.take();
        }
    }
    board.set_requested(false);

    for (name, letters) in [("medium text", 16_000), ("long text", 50_000)] {
        let mut chat = Vec::new();
        let question = format!("{}\n\nWhat is this text about? Answer in about 150 words.", text(letters));
        let asked = ask(&mut model, &mut chat, &question, Effort::Off);
        line(name, &asked);
        let asked = ask(&mut model, &mut chat, "Name three things that surprised you, in about 100 words.", Effort::Off);
        line("  goes on after it", &asked);
    }
    // Once more after all that: the experts of the long text lie on the card now.
    for (name, question) in [("story, at the end", STORY), ("code, at the end", CODE)] {
        let asked = ask(&mut model, &mut Vec::new(), question, Effort::Off);
        line(name, &asked);
    }
    model.close();
}

/// Run it as a program of its own each time, or the second start finds everything warm.
#[test]
#[ignore = "needs the model and the graphics card"]
fn real_limits_start() {
    let begin = Instant::now();
    let mut model = Connection::open(chosen());
    ready(&model);
    println!("LIMIT ready after {:.1} s", begin.elapsed().as_secs_f64());
    let mut chat = Vec::new();
    let asked = ask(&mut model, &mut chat, "Why is the sky blue? Two sentences.", Effort::High);
    println!("LIMIT first letter after {:.1} s more", asked.first.as_secs_f64());
    let asked = ask(&mut model, &mut chat, "And in the evening?", Effort::High);
    println!("LIMIT second question, first letter after {:.1} s", asked.first.as_secs_f64());
    let asked = ask(&mut model, &mut Vec::new(), "Name one river in France.", Effort::High);
    println!("LIMIT new chat, first letter after {:.1} s", asked.first.as_secs_f64());
    model.close();
}
