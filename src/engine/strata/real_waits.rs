//! What the real model must not read twice: the chat after a stop, and the start text of a new
//! chat. `cargo test --profile strata --features strata real_waits -- --ignored --nocapture`, with what
//! `real_model.rs` needs. `ANVILLM_DEBUG_TIMING=1` shows how much is read each time.

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::Strata;
use crate::effort::Effort;
use crate::engine::{Connection, News};
use crate::transcript::Message;

/// When to stop the model.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stop {
    Never,
    /// Once this part of what is new has been read.
    Reading(f32),
    Thinking,
    Writing,
}

struct Chat {
    model: Connection,
    messages: Vec<Message>,
    effort: Effort,
}

impl Chat {
    /// Asks, and gives the time until the first text.
    fn ask(&mut self, text: &str, stop: Stop) -> Duration {
        eprintln!("[ask] {stop:?} {:?}", self.effort);
        self.messages.push(Message::user(text));
        self.model.start(&self.messages, Path::new(""), self.effort);
        let asked = Instant::now();
        let (mut first, mut done) = (None, false);
        let mut answer = Message::default();
        while !done {
            sleep(Duration::from_millis(20));
            for news in self.model.poll() {
                first.get_or_insert_with(|| asked.elapsed());
                match news {
                    News::Thinking(piece) => answer.thinking += &piece,
                    News::Text(piece) => answer.source += &piece,
                    News::Done(_) => done = true,
                    News::Failed(problem) => panic!("{problem}"),
                }
            }
            let enough = match stop {
                Stop::Never => false,
                Stop::Reading(part) => self.model.reading().is_some_and(|read| read >= part),
                Stop::Thinking => answer.thinking.len() > 40,
                Stop::Writing => answer.source.len() > 200,
            };
            if enough {
                self.model.stop();
                break;
            }
        }
        let first = first.unwrap_or_else(|| asked.elapsed());
        println!("{stop:?}: {first:.1?}  {}", answer.source.replace('\n', " "));
        answer.text = answer.source.trim().to_owned();
        if !answer.text.is_empty() || !answer.thinking.is_empty() {
            self.messages.push(answer);
        }
        first
    }

    fn last(&self) -> &str {
        &self.messages.last().unwrap().text
    }
}

fn prices(first: usize) -> String {
    (first..first + 390).map(|n| format!("Item {n} costs {} kronor. ", n * 7 % 90)).collect()
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn nothing_is_read_twice() {
    let model = Connection::open(Box::new(Strata::beside_program()));
    let mut chat = Chat { model, messages: Vec::new(), effort: Effort::High };
    let quick = Duration::from_secs(4);

    chat.ask("What is the capital of Sweden? One word.", Stop::Never);
    for effort in [Effort::Off, Effort::High] {
        chat.effort = effort;
        chat.messages.clear();
        chat.ask("What is the capital of Norway? One word.", Stop::Never);
        chat.messages.clear();
        let first = chat.ask("Name one river in France.", Stop::Never);
        assert!(first < quick, "a new chat with {effort:?} took {first:.1?}");
    }

    chat.effort = Effort::Off;
    chat.messages.clear();
    chat.ask(&format!("{}\nWhat does item 1003 cost? One sentence.", prices(1000)), Stop::Never);
    assert!(chat.last().contains(&(1003 * 7 % 90).to_string()));
    chat.ask(&format!("{}\nWhat does item 2003 cost?", prices(2000)), Stop::Reading(0.3));
    // The rest of the stopped message is still new, but nothing before it.
    let first = chat.ask("What do item 1010 and item 2300 cost? One sentence.", Stop::Never);
    assert!(first < Duration::from_secs(25), "after a stop while reading: {first:.1?}");
    for item in [1010, 2300] {
        assert!(chat.last().contains(&(item * 7 % 90).to_string()), "{}", chat.last());
    }

    chat.ask("Write 300 words about the sea.", Stop::Writing);
    let first = chat.ask("What did you begin to write about? One word.", Stop::Never);
    assert!(first < quick, "after a stop while writing: {first:.1?}");
    assert!(chat.last().to_lowercase().contains("sea"));

    chat.effort = Effort::High;
    chat.messages.clear();
    chat.ask(&format!("{}\nWhat does item 3003 cost?", prices(3000)), Stop::Never);
    chat.ask("Which item is the cheapest? Think hard.", Stop::Thinking);
    let first = chat.ask("Never mind. What does item 3010 cost? One sentence.", Stop::Never);
    assert!(first < quick, "after a stop while thinking: {first:.1?}");
    assert!(chat.last().contains(&(3010 * 7 % 90).to_string()));
    chat.model.close();
}
