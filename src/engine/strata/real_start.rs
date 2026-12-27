//! Whether the start text that was saved at an earlier start answers the same as a start that
//! read it, and how the start file behaves when it is broken.
//!
//! Run `answers_the_same_from_the_file` twice as separate programs, the first with a fresh
//! `ANVILLM_WINDOW_DATA` folder (reads and saves) and the second with the same folder (restores):
//! compare the `START` lines. `gets_ready_without_asking_anything` shows which way a start takes
//! with `ANVILLM_DEBUG_TIMING=1`. `a_changed_prompt_reads_the_text_again` uses a copy of the data
//! folder, so one letter changed in the system prompt has to read the text again.

use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::Strata;
use crate::effort::Effort;
use crate::engine::{Connection, News, State};
use crate::transcript::Message;

const LOOK: Duration = Duration::from_millis(20);

fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| (sum ^ byte as u64).wrapping_mul(0x100_0000_01b3))
}

fn prices(first: usize) -> String {
    (first..first + 390).map(|n| format!("Item {n} costs {} kronor. ", n * 7 % 90)).collect()
}

struct Chat {
    model: Connection,
    messages: Vec<Message>,
    effort: Effort,
}

impl Chat {
    fn ask(&mut self, name: &str, question: impl Into<String>) {
        self.messages.push(Message::user(&question.into()));
        let begin = Instant::now();
        self.model.start(&self.messages, Path::new(""), self.effort);
        let (mut first, mut done) = (None, false);
        let mut answer = Message::default();
        while !done {
            sleep(LOOK);
            for news in self.model.poll() {
                first.get_or_insert_with(|| begin.elapsed());
                match news {
                    News::Thinking(piece) => answer.thinking += &piece,
                    News::Text(piece) => answer.source += &piece,
                    News::Done(_) => done = true,
                    News::Failed(problem) => panic!("{problem}"),
                }
            }
        }
        let all = format!("{}\n---\n{}", answer.thinking, answer.source);
        println!(
            "START {name}: hash={:016x} bytes={} first={:.1?} text={:?}",
            hash(&all),
            all.len(),
            first.unwrap_or_default(),
            answer.source
        );
        answer.text = answer.source.trim().to_owned();
        self.messages.push(answer);
    }

    fn new_chat(&mut self, effort: Effort) {
        self.messages.clear();
        self.effort = effort;
    }
}

fn wait_ready(model: &Connection, begin: Instant) {
    loop {
        match model.state() {
            State::Loading(_) => sleep(LOOK),
            State::Ready(_) => {
                println!("READY after {:.1?}", begin.elapsed());
                return;
            }
            State::Failed(problem) => panic!("{problem}"),
            State::Unloading | State::Unloaded => unreachable!("nobody unloads it"),
        }
    }
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn answers_the_same_from_the_file() {
    let begin = Instant::now();
    let mut chat = Chat {
        model: Connection::open(Box::new(Strata::beside_program())),
        messages: Vec::new(),
        effort: Effort::High,
    };
    wait_ready(&chat.model, begin);

    chat.new_chat(Effort::High);
    chat.ask("first", "Explain in one paragraph why the sky is blue.");
    chat.ask("goes on", "And why is it red in the evening?");
    chat.new_chat(Effort::High);
    chat.ask("long 1000", format!("{}\nWhat does item 1003 cost?", prices(1000)));
    chat.ask("long 2000", format!("{}\nWhat does item 2003 cost?", prices(2000)));
    chat.new_chat(Effort::Off);
    chat.ask("off simple", "Name two rivers in France. One line.");
    chat.ask("off long", format!("{}\nWhat does item 3003 cost?", prices(3000)));
    chat.ask("off to high", "What does item 3003 cost? One line.");
    chat.effort = Effort::High;
    chat.ask("high again", "Name the item from the answer before. One line.");
    chat.new_chat(Effort::High);
    chat.ask("compiler", "What is a compiler? Two sentences.");
    chat.ask("goes on again", "And what is an interpreter? Two sentences.");
    chat.model.close();
    while !matches!(chat.model.state(), State::Failed(_)) {
        sleep(LOOK);
    }

    let folder = std::env::temp_dir().join(format!("anvillm-real-start-tools-{}", crate::storage::new_id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut tools = super::real_tools::Chat::new(Connection::open(Box::new(Strata::beside_program())), folder.clone());
    let seen = tools.ask("Create hello.txt with the text: hello, then tell me what it says.", crate::tools::Answer::Allow);
    println!("START tools: hash={:016x} bytes={} text={:?}", hash(&seen.text), seen.text.len(), seen.text);
    tools.model.close();
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn gets_ready_without_asking_anything() {
    let begin = Instant::now();
    let mut model = Connection::open(Box::new(Strata::beside_program()));
    wait_ready(&model, begin);
    let closing = Instant::now();
    model.close();
    println!("CLOSED after {:.1?}", closing.elapsed());
}

/// Asks something with a rare made-up word and closes. The files are then searched for the word
/// and its token ids outside the chats.
#[test]
#[ignore = "needs the model and the graphics card"]
fn asks_a_rare_word_and_closes() {
    let begin = Instant::now();
    let mut chat = Chat {
        model: Connection::open(Box::new(Strata::beside_program())),
        messages: Vec::new(),
        effort: Effort::High,
    };
    wait_ready(&chat.model, begin);
    chat.new_chat(Effort::High);
    chat.ask("rare word", "What does the made-up word Zorblaxianquux mean? Answer in one sentence.");
    chat.model.close();
    while !matches!(chat.model.state(), State::Failed(_)) {
        sleep(LOOK);
    }
    let config = super::settings::Settings::beside_program().unwrap().config();
    let tokenizer = anvillm_engine_strata::tokenizer_from_file(&config.model).unwrap();
    let ids = tokenizer.encode("Zorblaxianquux").unwrap();
    println!("WORDTOKENS {ids:?}");
    println!("CLOSED after {:.1?}", begin.elapsed());
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn a_changed_prompt_reads_the_text_again() {
    let mut config = super::settings::Settings::beside_program().unwrap().config();
    config.tools_json = crate::engine::tools_json();
    config.effort = super::effort(Effort::High);
    let file: PathBuf = super::start::file(config.effort).expect("ANVILLM_WINDOW_DATA");
    use anvillm_engine_strata::families::qwen4::Qwen4;
    let normal = anvillm_engine_strata::start_text(&Qwen4, crate::engine::SYSTEM, &config.tools_json, config.effort).unwrap();
    let system = crate::engine::SYSTEM.replacen('a', "b", 1);
    assert_ne!(system, crate::engine::SYSTEM, "the system prompt has no letter a");
    let changed = anvillm_engine_strata::start_text(&Qwen4, &system, &config.tools_json, config.effort).unwrap();
    assert_ne!(normal, changed);
    println!("[start-test] one letter of the system prompt changed; prompt {} -> {} chars", normal.len(), changed.len());
    anvillm_engine_strata::with_model(&config, |mut loaded| {
        let tokens = loaded.tokenizer.encode(&changed)?;
        println!("[start-test] changed start text has {} tokens", tokens.len());
        super::start::get_ready(&mut loaded, &config, &tokens, Some(&file), &|| false)?;
        Ok(())
    })
    .unwrap();
}
