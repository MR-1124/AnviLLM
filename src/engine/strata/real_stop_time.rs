//! How long a stop takes: from the Stop until the next question starts to be read, after a stop
//! while reading and while writing.
//! `cargo test --profile strata --features strata real_stop_time -- --ignored --nocapture`

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::Strata;
use crate::effort::Effort;
use crate::engine::{Connection, News};
use crate::transcript::Message;

fn prices(first: usize, count: usize) -> String {
    (first..first + count).map(|n| format!("Item {n} costs {} kronor. ", n * 7 % 90)).collect()
}

/// Waits for the current answer to end.
fn wait_done(model: &mut Connection) {
    loop {
        sleep(Duration::from_millis(20));
        for news in model.poll() {
            match news {
                News::Failed(problem) => panic!("{problem}"),
                News::Done(_) => return,
                _ => {}
            }
        }
    }
}

/// Starts the question and returns the time from the Stop until the next question is being read.
fn stopped_to_reading(model: &mut Connection, messages: &mut Vec<Message>, question: &str, reading: bool) -> (Duration, f32) {
    messages.push(Message::user(question));
    model.start(messages, Path::new(""), Effort::Off);
    let mut seen = 0.0_f32;
    let mut written = String::new();
    loop {
        sleep(Duration::from_millis(10));
        for news in model.poll() {
            match news {
                News::Text(piece) => written += &piece,
                News::Failed(problem) => panic!("{problem}"),
                _ => {}
            }
        }
        if let Some(fraction) = model.reading() {
            seen = fraction;
            if reading && fraction >= 0.1 {
                break;
            }
        }
        if !reading && written.chars().count() > 100 {
            break;
        }
    }
    let stopped = Instant::now();
    model.stop();
    messages.pop();

    messages.push(Message::user("What is 2 + 2? Only the number."));
    let next = messages.len() - 1;
    model.start(messages, Path::new(""), Effort::Off);
    let mut until_read = None;
    loop {
        sleep(Duration::from_millis(5));
        let news = model.poll();
        if until_read.is_none() && model.reading().is_some() {
            until_read = Some(stopped.elapsed());
        }
        if news.iter().any(|one| matches!(one, News::Done(_))) {
            break;
        }
    }
    let elapsed = until_read.unwrap_or_else(|| stopped.elapsed());
    messages.truncate(next);
    (elapsed, seen)
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn a_stop_is_heard_soon() {
    let mut model = Connection::open(Box::new(Strata::beside_program()));
    let mut messages = Vec::new();
    // Warm up the model and the start text.
    messages.push(Message::user("What is 2 + 2? Only the number."));
    model.start(&messages, Path::new(""), Effort::Off);
    wait_done(&mut model);
    messages.clear();

    let long = format!("{}\nWhat does item 4003 cost?", prices(4000, 1000));
    let (while_reading, fraction) = stopped_to_reading(&mut model, &mut messages, &long, true);
    println!("LIMIT stop to next read, while reading: {:.2} s (stop asked at reading {fraction:.2})", while_reading.as_secs_f64());

    let (while_writing, _) = stopped_to_reading(&mut model, &mut messages, "Write a story about the sea, about 300 words.", false);
    println!("LIMIT stop to next read, while writing: {:.2} s", while_writing.as_secs_f64());
    model.close();
}
