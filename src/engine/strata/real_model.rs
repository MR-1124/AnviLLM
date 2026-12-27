//! The connection with the real model, used exactly as the window uses it, without a window.
//!
//! It needs the graphics card and `anvillm-model.json` beside the test program:
//! `cargo test --profile strata --features strata real_model -- --ignored --nocapture`

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::Strata;
use crate::effort::Effort;
use crate::engine::{Connection, News, State};
use crate::experts::{Place, LAYERS};
use crate::transcript::Message;

const LOOK: Duration = Duration::from_millis(50);

pub(super) struct Chat {
    pub model: Connection,
    pub messages: Vec<Message>,
}

impl Chat {
    /// Asks and waits for the answer, or stops it when `enough` says so.
    pub fn ask(&mut self, text: &str, mut enough: impl FnMut(&Message, Option<f32>) -> bool) {
        self.messages.push(Message::user(text));
        self.model.start(&self.messages, Path::new(""), Effort::Off);
        let asked = Instant::now();
        let mut first = None;
        let mut answer = Message::default();
        let end = 'answer: loop {
            sleep(LOOK);
            for news in self.model.poll() {
                match news {
                    News::Thinking(piece) => answer.thinking += &piece,
                    News::Text(piece) => answer.source += &piece,
                    News::Done(usage) => break 'answer format!("context {}", usage.context),
                    News::Failed(problem) => panic!("{problem}"),
                }
                first.get_or_insert_with(|| asked.elapsed());
            }
            if enough(&answer, self.model.reading()) {
                self.model.stop();
                break "stopped".to_owned();
            }
        };
        println!("first text after {first:.1?}, {}, {end}", self.model.speed());
        println!("  {}", answer.source.chars().take(160).collect::<String>().replace('\n', " "));
        answer.text = answer.source.clone();
        self.messages.push(answer);
    }
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn answers_goes_on_and_stops() {
    let started = Instant::now();
    let model = Connection::open(Box::new(Strata::beside_program()));
    let mut chat = Chat { model, messages: Vec::new() };
    let to_the_end = |_: &Message, _: Option<f32>| false;

    println!("asked while loading");
    chat.ask("What is the capital of Sweden? One sentence.", to_the_end);
    println!("loaded and answered after {:.1?}: {:?}", started.elapsed(), chat.model.info());
    assert!(chat.messages[1].text.contains("Stockholm"));

    println!("a long message");
    let long: String = (0..400).map(|n| format!("Item {n} costs {} kronor. ", n * 7 % 90)).collect();
    chat.ask(&format!("{long}\nWhat does item 3 cost? One sentence."), to_the_end);
    assert!(chat.messages[3].text.contains("21"));

    println!("a short message after it, with the brain open");
    let board = chat.model.experts();
    board.set_requested(true);
    let mut uses = Vec::new();
    chat.ask("Write 150 words about the sea.", |_, _| {
        uses.extend(board.take());
        false
    });
    board.set_requested(false);
    let layers: std::collections::BTreeSet<_> = uses.iter().flatten().map(|used| used.layer).collect();
    let places = [Place::Gpu, Place::Copied, Place::Cpu]
        .map(|place| uses.iter().flatten().filter(|used| used.place == place).count());
    println!("{} steps, {} layers, gpu/copied/cpu {places:?}", uses.len(), layers.len());
    for (step, used) in uses.iter().enumerate() {
        let mut each = [0; LAYERS];
        used.iter().for_each(|used| each[usize::from(used.layer)] += 1);
        if step < 10 {
            println!("  step {step}: {} layers, experts per layer {each:?}", each.iter().filter(|&&n| n > 0).count());
        }
        // Eight per token, and one guessed token at most.
        assert!(each.iter().all(|n| (8..=16).contains(n)), "step {step}: {each:?}");
    }

    println!("the same with the brain closed");
    chat.ask("Write 150 words about mountains.", to_the_end);

    println!("stop while writing");
    chat.ask("Write a long story.", |answer, _| answer.source.len() > 200);
    println!("stop while reading");
    chat.ask(&format!("{long}{long}\nSum it up."), |_, reading| reading.is_some());
    println!("after the stops");
    chat.ask("What is 2 + 2? Only the number.", to_the_end);
    assert!(chat.messages.last().is_some_and(|answer| answer.text.contains('4')));

    let closing = Instant::now();
    chat.model.close();
    println!("closed after {:.1?}", closing.elapsed());
    assert!(matches!(chat.model.state(), State::Failed(_)), "the model has let go of its memory");
    assert_eq!(layers.len(), 40);
}
