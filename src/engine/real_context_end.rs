//! An answer that reaches the end of the context, against the stopwatch, for whichever engine is
//! built in. It needs what `real_model.rs` needs, and in `anvillm-model.json` a `ctx-size` of 6144
//! and `predict` -1: more than 4,000 tokens are left for the answer then.

use std::time::Instant;

use super::real_limits::{ask, line, ready};
use super::{chosen, Connection};
use crate::effort::Effort;

const LONG: &str = "Write a novel with 100 numbered chapters of about 100 words each. Write all of them, one after the other, without a break or a question.";

#[test]
#[ignore = "needs the model and the graphics card"]
fn real_context_end() {
    let mut model = Connection::open(chosen());
    ready(&model);
    let mut chat = Vec::new();
    let begin = Instant::now();
    let asked = ask(&mut model, &mut chat, LONG, Effort::Off);
    line("to the end", &asked);
    let end: String = chat[1].text.chars().rev().take(80).collect::<Vec<_>>().into_iter().rev().collect();
    println!(
        "LIMIT {} tokens in {:.1} s by the stopwatch, context {}, the end: {}",
        asked.usage.written, begin.elapsed().as_secs_f64(), asked.usage.context, end.replace('\n', " / "),
    );
    // The long answer doesn't fit any more, and the chat goes on.
    line("  goes on", &ask(&mut model, &mut chat, "Name one river in France. One word.", Effort::Off));
    println!("LIMIT the next answer: {}", chat[3].text.trim());
    model.close();
}
