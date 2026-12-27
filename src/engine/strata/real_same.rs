//! The model's memory after a stop is clean. Chat A runs three questions to their end; Chat B
//! stops a long extra question while it is read and takes it out again; Chat C stops it while it
//! is written. The third answer must be equal letter for letter.
//!
//! Needs `"temp": 0` in the test copy of `anvillm-model.json` beside the test program:
//! `cargo test --profile strata --features strata real_same -- --ignored --nocapture`

use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use super::Strata;
use crate::effort::Effort;
use crate::engine::{Connection, News};
use crate::transcript::Message;

#[derive(Clone, Copy, PartialEq)]
enum Stop {
    Never,
    /// After the first chunk of a long question is read (about a third).
    Reading,
    /// In the middle of the answer.
    Writing,
}

struct Chat {
    model: Connection,
    messages: Vec<Message>,
}

impl Chat {
    /// Asks and returns the answer as the model wrote it, or the part before a stop.
    fn ask(&mut self, text: &str, stop: Stop) -> String {
        self.messages.push(Message::user(text));
        self.model.start(&self.messages, Path::new(""), Effort::Off);
        let mut answer = Message::default();
        let mut done = false;
        while !done {
            sleep(Duration::from_millis(20));
            for news in self.model.poll() {
                match news {
                    News::Text(piece) => answer.source += &piece,
                    News::Thinking(piece) => answer.thinking += &piece,
                    News::Done(_) => done = true,
                    News::Failed(problem) => panic!("{problem}"),
                }
            }
            let stop_now = match stop {
                Stop::Never => false,
                // One chunk of 2,048 tokens is about a third of 12,000.
                Stop::Reading => self.model.reading().is_some_and(|done| done >= 0.1),
                Stop::Writing => answer.source.chars().count() > 200,
            };
            if stop_now {
                self.model.stop();
                break;
            }
        }
        let written = answer.source.clone();
        if stop == Stop::Never {
            answer.text = answer.source.trim().to_owned();
            self.messages.push(answer);
        }
        written
    }

    /// A stopped extra question that is taken out of the chat again.
    fn stopped_extra(&mut self, text: &str, stop: Stop) {
        let _ = self.ask(text, stop);
        self.messages.pop();
        sleep(Duration::from_millis(200));
    }

    fn new_chat(&mut self) {
        self.messages.clear();
    }
}

fn long(first: usize) -> String {
    let items: String = (first..first + 1000).map(|n| format!("Item {n} costs {} kronor. ", n * 7 % 90)).collect();
    format!("{items}\nWhat does item {} cost?", first + 3)
}

const Q1: &str = "Write one short sentence about the sea.";
const Q2: &str = "Name two rivers in France. One line.";
const Q3: &str = "What is 17 plus 25? Only the number.";

/// A short sum of an answer.
fn sum(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| (sum ^ byte as u64).wrapping_mul(0x100_0000_01b3))
}

fn run_a(chat: &mut Chat) -> String {
    chat.new_chat();
    let _ = chat.ask(Q1, Stop::Never);
    let _ = chat.ask(Q2, Stop::Never);
    chat.ask(Q3, Stop::Never)
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn a_stop_leaves_the_memory_clean() {
    let model = Connection::open(Box::new(Strata::beside_program()));
    let mut chat = Chat { model, messages: Vec::new() };

    let first = run_a(&mut chat);
    println!("A1: {:016x} {first:?}", sum(&first));
    let second = run_a(&mut chat);
    println!("A2: {:016x} {second:?}", sum(&second));
    if first != second {
        let at = first.bytes().zip(second.bytes()).position(|(a, b)| a != b);
        println!("A differs from A at byte {at:?} ({} vs {} bytes)", first.len(), second.len());
    }
    assert_eq!(first, second, "temperature 0 gives the same answer twice");

    chat.new_chat();
    let _ = chat.ask(Q1, Stop::Never);
    let _ = chat.ask(Q2, Stop::Never);
    chat.stopped_extra(&long(3000), Stop::Reading);
    let b = chat.ask(Q3, Stop::Never);
    println!("B:  {:016x} {b:?}", sum(&b));
    assert_eq!(b, first, "after a stop while reading");

    chat.new_chat();
    let _ = chat.ask(Q1, Stop::Never);
    let _ = chat.ask(Q2, Stop::Never);
    chat.stopped_extra("Write a long story about a lighthouse keeper. Write about 400 words.", Stop::Writing);
    let c = chat.ask(Q3, Stop::Never);
    println!("C:  {:016x} {c:?}", sum(&c));
    assert_eq!(c, first, "after a stop while writing");
    chat.model.close();
}
