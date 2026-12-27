//! The speed behind the window's connection:
//! `cargo test --profile strata --features strata real_speed -- --ignored --nocapture`, with what
//! `real_model.rs` needs.

use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use super::Strata;
use crate::effort::Effort;
use crate::engine::{Connection, News};
use crate::transcript::Message;

const ESSAY: &str = "Write about 350 words about the sea.";

/// About 4,500 tokens that the model has not read before.
fn long(first: usize) -> String {
    let items: String = (first..first + 390).map(|n| format!("Item {n} costs {} kronor. ", n * 7 % 90)).collect();
    format!("{items}\nWhat does item {} cost? One sentence.", first + 3)
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn reads_and_writes_at_full_speed() {
    let mut model = Connection::open(Box::new(Strata::beside_program()));
    let board = model.experts();
    let questions = [
        (long(1000), false),
        (long(2000), false),
        (long(3000), true),
        (ESSAY.to_owned(), false),
        (ESSAY.to_owned(), true),
        (ESSAY.to_owned(), false),
        (ESSAY.to_owned(), true),
    ];
    for (question, brain) in questions {
        board.set_requested(brain);
        eprintln!("[ask] brain={brain}");
        // Every question is a new chat.
        model.start(&[Message::user(&question)], Path::new(""), Effort::Off);
        let mut going = true;
        while going {
            sleep(Duration::from_millis(50));
            board.take();
            for news in model.poll() {
                match news {
                    News::Failed(problem) => panic!("{problem}"),
                    News::Done(usage) => {
                        let speed = |tokens: usize, time: Duration| tokens as f64 / time.as_secs_f64().max(0.001);
                        if let Some((tokens, time)) = usage.read {
                            eprintln!("  prefill {tokens} tokens, {:.1} tok/s", speed(tokens, time));
                        }
                        eprintln!("  decode {} tokens, {:.1} tok/s", usage.written, speed(usage.written, usage.writing));
                        going = false;
                    }
                    _ => {}
                }
            }
        }
    }
    model.close();
}
