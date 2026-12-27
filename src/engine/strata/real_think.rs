//! The four thinking settings and the thinking-budget limit, through the real connection.
//! `cargo test --profile strata --features strata real_think -- --ignored --nocapture`,
//! with what `real_model.rs` needs. The limit test expects `"predict": 600`.

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::Strata;
use crate::effort::Effort;
use crate::engine::{Connection, News, State, Usage};
use crate::transcript::Message;

fn ready(model: &Connection) {
    loop {
        match model.state() {
            State::Loading(_) => sleep(Duration::from_millis(20)),
            State::Ready(_) => return,
            State::Failed(problem) => panic!("{problem}"),
            State::Unloading | State::Unloaded => unreachable!("nobody unloads it"),
        }
    }
}

struct Reply {
    thinking: String,
    source: String,
    usage: Usage,
    first_think: Option<Duration>,
    first_text: Option<Duration>,
}

fn listen(model: &mut Connection, shown: &mut Vec<(bool, String)>) -> Reply {
    let asked = Instant::now();
    let mut reply = Reply {
        thinking: String::new(),
        source: String::new(),
        usage: Usage::default(),
        first_think: None,
        first_text: None,
    };
    loop {
        sleep(Duration::from_millis(20));
        for news in model.poll() {
            match news {
                News::Thinking(piece) => {
                    reply.first_think.get_or_insert_with(|| asked.elapsed());
                    reply.thinking += &piece;
                    shown.push((true, piece));
                }
                News::Text(piece) => {
                    reply.first_text.get_or_insert_with(|| asked.elapsed());
                    reply.source += &piece;
                    shown.push((false, piece));
                }
                News::Done(usage) => {
                    reply.usage = usage;
                    return reply;
                }
                News::Failed(problem) => panic!("{problem}"),
            }
        }
    }
}

fn ask(model: &mut Connection, messages: &[Message], effort: Effort) -> Reply {
    let mut shown = Vec::new();
    model.start(messages, Path::new(""), effort);
    listen(model, &mut shown)
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn four_efforts_keep_thoughts_and_answer_apart() {
    let mut model = Connection::open(Box::new(Strata::beside_program()));
    ready(&model);
    for effort in [Effort::Off, Effort::Low, Effort::High, Effort::XHigh] {
        let messages = [Message::user("What is 17 times 23? Answer with only the number.")];
        let reply = ask(&mut model, &messages, effort);
        let thinking = reply.first_text.zip(reply.first_think).map(|(t, f)| t.saturating_sub(f));
        println!(
            "EFFORT {effort:?} thinking={:.2?} writing={:.2?} think_chars={} answer_chars={} | think={:?} answer={:?}",
            thinking.unwrap_or_default(),
            reply.usage.writing,
            reply.thinking.chars().count(),
            reply.source.chars().count(),
            reply.thinking.chars().take(60).collect::<String>().replace('\n', " "),
            reply.source.trim().chars().take(40).collect::<String>(),
        );
        assert!(!reply.source.trim().is_empty(), "{effort:?}: no answer");
        if effort == Effort::Off {
            assert!(reply.thinking.is_empty(), "Off produced thoughts: {:?}", reply.thinking);
            assert!(reply.first_think.is_none(), "Off sent a Thinking piece");
        } else {
            assert!(!reply.thinking.is_empty(), "{effort:?}: no thoughts");
        }
    }
    model.close();
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn the_limit_nudges_closes_and_the_next_question_reads_only_new() {
    let mut model = Connection::open(Box::new(Strata::beside_program()));
    ready(&model);
    let hard = "Find every integer n from 1 to 200 such that n^2 + 3n + 2 divides 1000. Show every step of your work, check each case, and finish with a short answer.";
    let mut messages = vec![Message::user(hard)];
    let reply = ask(&mut model, &messages, Effort::XHigh);
    let hint = reply.thinking.contains("[Thinking budget is almost reached.");
    println!(
        "LIMIT first think_chars={} answer_chars={} written={} hint_shown={hint}",
        reply.thinking.chars().count(),
        reply.source.chars().count(),
        reply.usage.written,
    );
    println!("LIMIT thoughts tail: {:?}", reply.thinking.chars().rev().take(80).collect::<String>().chars().rev().collect::<String>().replace('\n', " "));
    println!("LIMIT answer head: {:?}", reply.source.trim().chars().take(100).collect::<String>().replace('\n', " "));
    assert!(hint, "the 70% hint did not come; think_chars={}", reply.thinking.chars().count());
    assert!(!reply.source.trim().is_empty(), "no answer came after the thoughts");

    let mut answer = Message::default();
    answer.text = reply.source.trim().to_owned();
    answer.source = reply.source.clone();
    answer.thinking = reply.thinking.clone();
    messages.push(answer);
    messages.push(Message::user("What is 2 + 2? One word."));
    let next = ask(&mut model, &messages, Effort::XHigh);
    let new = next.usage.read.map_or(0, |(tokens, _)| tokens);
    println!(
        "LIMIT next new={new} prompt_read={} answer={:?}",
        next.usage.read.map_or(Duration::ZERO, |(_, time)| time).as_secs_f64(),
        next.source.trim().chars().take(40).collect::<String>()
    );
    let shown = next.source.trim().to_lowercase();
    assert!(shown.contains('4') || shown.contains("four"), "next answer wrong: {:?}", next.source);
    assert!(new < 200, "the next question read {new} tokens, not only what is new");
    model.close();
}
