//! The wait for the first word after a long chat has made room, with and without reading ahead.
//!
//! `cargo test --profile strata --features strata real_read_ahead -- --ignored --nocapture`, with
//! what `real_model.rs` needs. With `"temp": 0` in its settings the answers can be compared.

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::Strata;
use crate::effort::Effort;
use crate::engine::{Connection, News, Usage};
use crate::tidy::{tidy, Moment};
use crate::tools::{Activity, Call, State};
use crate::transcript::Message;

struct Heard {
    text: String,
    first: Duration,
    usage: Usage,
}

fn ask(model: &mut Connection, chat: &mut Vec<Message>, text: &str) -> Heard {
    chat.push(Message::user(text));
    model.start(chat, Path::new(""), Effort::Off);
    let (asked, mut first, mut answer) = (Instant::now(), None, Message::default());
    loop {
        sleep(Duration::from_millis(20));
        for news in model.poll() {
            first.get_or_insert_with(|| asked.elapsed());
            match news {
                News::Thinking(piece) => answer.thinking += &piece,
                News::Text(piece) => answer.source += &piece,
                News::Failed(problem) => panic!("{problem}"),
                News::Done(usage) => {
                    answer.text = answer.source.trim().to_owned();
                    let text = answer.text.clone();
                    chat.push(answer);
                    return Heard { text, first: first.unwrap(), usage };
                }
            }
        }
    }
}

/// Old rounds with price lists as the results of tools: about 24,000 tokens in all.
fn long_chat() -> Vec<Message> {
    let mut chat = Vec::new();
    for list in 1..=7 {
        let first = list * 1000;
        let prices: String = (first..first + 270).map(|n| format!("Item {n} costs {} kronor. ", n * 7 % 90)).collect();
        let call = Call::known("read_file", vec![("path".to_owned(), format!("prices-{list}.txt"))]).unwrap();
        let mut activity = Activity::new(Ok(call));
        (activity.state, activity.result) = (State::Done, prices);
        let source = format!(
            "<tool_call>\n<function=read_file>\n<parameter=path>\nprices-{list}.txt\n</parameter>\n</function>\n</tool_call>"
        );
        let text = format!("I have read list {list}. It has 270 items.");
        chat.push(Message::user(&format!("Read prices-{list}.txt.")));
        chat.push(Message { source, tools: vec![activity], ..Message::default() });
        chat.push(Message { source: text.clone(), text, ..Message::default() });
    }
    chat
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn real_read_ahead() {
    let mut model = Connection::open(Box::new(Strata::beside_program()));
    let mut results = Vec::new();
    // The first round only warms the experts up.
    for (round, ahead) in [false, false, true, false, true].into_iter().enumerate() {
        let mut chat = long_chat();
        let before = ask(&mut model, &mut chat, "What does item 7003 cost? One sentence.");
        let size = model.info().unwrap().context_tokens;
        let left = tidy(&mut chat, before.usage.context, size, Moment::Asked);
        assert!(left.is_some(), "nothing was tidied");
        let begin = Instant::now();
        if ahead {
            model.read_ahead(&chat, Path::new(""), Effort::Off);
            while model.reads_ahead() {
                sleep(Duration::from_millis(20));
            }
        }
        let reading = begin.elapsed();
        let after = ask(&mut model, &mut chat, "How many items does list 7 have? One sentence.");
        let story = ask(&mut model, &mut chat, "Write 150 words about the sea.");
        println!(
            "AHEAD {ahead}: context {} before, {} after | read ahead {reading:.1?} | first word after {:.1?} | read {:?} | decode {:.1} tok/s",
            before.usage.context, after.usage.context, after.first, after.usage.read,
            story.usage.written as f64 / story.usage.writing.as_secs_f64(),
        );
        println!("  {}\n  {}", after.text, story.text.replace('\n', " "));
        assert!(after.text.contains("270"), "{}", after.text);
        if round > 0 {
            results.push((ahead, after.first));
        }
    }
    for (ahead, first) in results {
        assert!(!ahead || first < Duration::from_secs(3), "the chat was read again: {first:.1?}");
    }

    // The lists themselves are gone by then, so the question is about what Qwen said of them.
    // A question that comes while it still reads waits for the rest only, and is answered right.
    let mut chat = long_chat();
    let before = ask(&mut model, &mut chat, "What does item 7003 cost? One sentence.");
    let size = model.info().unwrap().context_tokens;
    tidy(&mut chat, before.usage.context, size, Moment::Asked).unwrap();
    model.read_ahead(&chat, Path::new(""), Effort::Off);
    sleep(Duration::from_secs(2));
    let after = ask(&mut model, &mut chat, "How many items does list 7 have? One sentence.");
    println!("AHEAD, asked after 2 s: first word after {:.1?} | read {:?}", after.first, after.usage.read);
    assert!(after.text.contains("270"), "{}", after.text);

    // Another chat stops it.
    model.read_ahead(&long_chat(), Path::new(""), Effort::Off);
    sleep(Duration::from_secs(1));
    let other = ask(&mut model, &mut Vec::new(), "What is the capital of Sweden? One word.");
    println!("AHEAD, another chat after 1 s: first word after {:.1?}", other.first);
    assert!(other.text.contains("Stockholm"));
    model.close();
}
