//! How often the real model reacts with an emoji, on High, each message in a new chat. It only
//! fails when an answer is missing: the numbers are for a person to judge a new wording by.
//!
//! `cargo test --profile strata --features strata real_react -- --ignored --nocapture`, with what
//! `real_model.rs` needs.

use super::real_tools::Chat;
use super::Strata;
use crate::engine::Connection;
use crate::tools::{Answer, State};

const TIMES: usize = 2;
const WARM: [&str; 3] = [
    "I passed my driving test today, on the first try! I'm so happy!",
    "Thank you, that fixed it! You just saved my whole evening.",
    "Why do programmers prefer dark mode? Because light attracts bugs!",
];
const WORK: [&str; 3] = [
    "What does the ? operator do in Rust? Two sentences.",
    "Make a file todo.txt with the line: buy milk",
    "What is the capital of Australia?",
];

#[test]
#[ignore = "needs the model and the graphics card"]
fn reacts_now_and_then() {
    let folder = std::env::temp_dir().join(format!("anvillm-real-react-{}", crate::storage::new_id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut chat = Chat::new(Connection::open(Box::new(Strata::beside_program())), folder.clone());
    let mut lines = Vec::new();
    let mut missing = Vec::new();
    for (kind, questions) in [("warm", WARM), ("work", WORK)] {
        let mut reactions = 0;
        for question in questions {
            for _ in 0..TIMES {
                chat.messages.clear();
                let seen = chat.ask(question, Answer::Allow);
                let reacted = seen.states("react").contains(&State::Done);
                reactions += usize::from(reacted);
                let words = seen.text.split_whitespace().count();
                lines.push(format!("{kind} reaction: {reacted}, words: {words} | {question}"));
                if words == 0 {
                    missing.push(question);
                }
            }
        }
        lines.push(format!("{kind}: {reactions} of {} got a reaction", questions.len() * TIMES));
    }
    chat.model.close();
    let _ = std::fs::remove_dir_all(&folder);
    println!("\nSUMMARY\n{}", lines.join("\n"));
    assert!(missing.is_empty(), "no answer to {missing:?}");
}
