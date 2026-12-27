//! One job with many steps that doesn't fit in the context: how much is read again, and whether the
//! model still knows what it saw at the start.
//!
//! `real_long_job -- --ignored --nocapture`, with what `real_model.rs` needs. Once as it is, and
//! once with `ANVILLM_ROOM_EARLY=0`, which is the switch in the settings turned off.

use super::real_tools::Chat;
use super::Strata;
use crate::engine::Connection;
use crate::tools::Answer;

const WORDS: [&str; 12] = [
    "anvil", "birch", "copper", "dune", "ember", "fjord", "granite", "harbor", "iris", "juniper", "kettle", "lantern",
];

#[test]
#[ignore = "needs the model and the graphics card"]
fn real_long_job() {
    let folder = std::env::temp_dir().join(format!("anvillm-long-job-{}", crate::storage::new_id()));
    std::fs::create_dir_all(&folder).unwrap();
    for (at, word) in WORDS.iter().enumerate() {
        let line = |n: usize| format!("Entry {n}: {} boxes, shelf {}.\n", n * (at + 3) % 97, n * 7 % 31);
        let (before, after): (String, String) = ((0..110).map(line).collect(), (110..220).map(line).collect());
        std::fs::write(folder.join(format!("part-{:02}.txt", at + 1)), format!("{before}The word is {word}.\n{after}")).unwrap();
    }
    let mut chat = Chat::new(Connection::open(Box::new(Strata::beside_program())), folder.clone());
    let seen = chat.ask(
        "Read part-01.txt to part-12.txt, one file in each step. In each of them stands \"The word is\" and a word. \
         Say each word when you find it. At the end, list all twelve in order.",
        Answer::AllowForChat,
    );
    let last = chat.messages.last().unwrap().text.to_lowercase();
    let known = WORDS.iter().filter(|word| last.contains(*word)).count();
    let read: Vec<usize> = seen.rounds.iter().map(|(read, _)| read.unwrap_or(0)).collect();
    println!("LONG JOB {} rounds, {} tokens read: {read:?}, {known} of 12 words at the end", read.len(), read.iter().sum::<usize>());
    chat.model.close();
    std::fs::remove_dir_all(&folder).unwrap();
}
