//! Whether unloading really gives the memory back, and whether the model answers after it was loaded
//! again. `cargo test --profile strata --features strata real_unload -- --ignored --nocapture`, with
//! what `real_model.rs` needs. Three rounds, because a little that stays behind adds up.
//!
//! "after unloading" must be close to "before" on the card every time. In RAM a few hundred MB
//! may stay the first time, but it must not grow from round to round.

use std::path::Path;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::Strata;
use crate::effort::Effort;
use crate::engine::{Connection, News, State};
use crate::memory::private_bytes;
use crate::transcript::Message;

const LOOK: Duration = Duration::from_millis(20);

fn tell(when: &str) {
    let smi = Command::new("nvidia-smi").args(["--query-gpu=memory.used", "--format=csv,noheader"]).output();
    let card = smi.map_or_else(|_| "unknown".to_owned(), |out| String::from_utf8_lossy(&out.stdout).trim().to_owned());
    println!("UNLOAD {when}: {} MB in RAM, {card} on the card", private_bytes().unwrap_or(0) >> 20);
}

fn wait_for(model: &Connection, done: impl Fn(&State) -> bool) {
    loop {
        match model.state() {
            State::Failed(problem) => panic!("{problem}"),
            state if done(&state) => return,
            _ => sleep(LOOK),
        }
    }
}

fn answer(model: &mut Connection) -> String {
    model.start(&[Message::user("Name two rivers in France. One line.")], Path::new(""), Effort::Off);
    let mut text = String::new();
    loop {
        sleep(LOOK);
        for news in model.poll() {
            match news {
                News::Thinking(_) => {}
                News::Text(piece) => text += &piece,
                News::Done(_) => return text,
                News::Failed(problem) => panic!("{problem}"),
            }
        }
    }
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn gives_the_memory_back_and_comes_again() {
    tell("before");
    let mut model = Connection::open(Box::new(Strata::beside_program()));
    for round in 1..=3 {
        let begin = Instant::now();
        wait_for(&model, |state| matches!(state, State::Ready(_)));
        println!("UNLOAD round {round}: loaded after {:.1?}, says {:?}", begin.elapsed(), answer(&mut model));
        tell("loaded");
        let begin = Instant::now();
        model.unload();
        wait_for(&model, |state| *state == State::Unloaded);
        println!("UNLOAD round {round}: unloaded after {:.1?}", begin.elapsed());
        tell("after unloading");
        if round < 3 {
            model.replace(Box::new(Strata::beside_program()));
        }
    }
    model.close();
}
