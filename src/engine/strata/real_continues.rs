//! How many tokens each case reads again (step 6's table), with thinking on and off.
//! `cargo test --profile strata --features strata real_continues -- --ignored --nocapture`,
//! with what `real_model.rs` needs (settings copy with `predict: 500`).

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::Strata;
use crate::effort::Effort;
use crate::engine::{Connection, News};
use crate::tools::{self, Activity, State};
use crate::transcript::Message;

#[derive(Clone, Copy, PartialEq)]
enum Stop {
    Never,
    Thinking,
    Writing,
}

struct Reply {
    text: String,
    thinking: String,
    source: String,
    new: Option<usize>,
    prompt: usize,
    first: Duration,
}

struct Chat {
    model: Connection,
    messages: Vec<Message>,
}

impl Chat {
    fn start(&mut self, effort: Effort) {
        self.model.start(&self.messages, Path::new(""), effort);
    }

    fn listen(&mut self, stop: Stop) -> Reply {
        let asked = Instant::now();
        let mut reply = Reply {
            text: String::new(),
            thinking: String::new(),
            source: String::new(),
            new: None,
            prompt: 0,
            first: Duration::ZERO,
        };
        let mut first = None;
        loop {
            sleep(Duration::from_millis(20));
            for news in self.model.poll() {
                first.get_or_insert_with(|| asked.elapsed());
                match news {
                    News::Thinking(piece) => reply.thinking += &piece,
                    News::Text(piece) => reply.source += &piece,
                    News::Done(usage) => {
                        reply.new = usage.read.map(|(tokens, _)| tokens);
                        reply.prompt = usage.context.saturating_sub(usage.written);
                        reply.text = reply.source.clone();
                        reply.first = first.unwrap_or_else(|| asked.elapsed());
                        return reply;
                    }
                    News::Failed(problem) => panic!("{problem}"),
                }
            }
            let enough = match stop {
                Stop::Never => false,
                Stop::Thinking => reply.thinking.len() > 40,
                Stop::Writing => reply.source.chars().count() > 120,
            };
            if enough {
                self.model.stop();
                break;
            }
        }
        reply.text = reply.source.trim().to_owned();
        reply.first = first.unwrap_or_else(|| asked.elapsed());
        reply
    }

    /// Asks, remembers the answer in the chat, and gives its numbers.
    fn ask(&mut self, text: &str, effort: Effort, stop: Stop) -> Reply {
        self.messages.push(Message::user(text));
        self.start(effort);
        let reply = self.listen(stop);
        let mut answer = Message::default();
        answer.text = reply.source.trim().to_owned();
        answer.source = reply.source.clone();
        answer.thinking = reply.thinking.clone();
        if !answer.text.is_empty() || !answer.thinking.is_empty() {
            self.messages.push(answer);
        }
        reply
    }

    fn new_chat(&mut self) {
        self.messages.clear();
    }
}

fn line(name: &str, effort: Effort, reply: &Reply) {
    let new = reply.new.map_or("none".to_owned(), |tokens| tokens.to_string());
    println!(
        "CASE {name:<22} effort={effort:?} new={new:>5} prompt={:>5} first={:.1?}  {:?}",
        reply.prompt,
        reply.first,
        reply.text.chars().take(40).collect::<String>().replace('\n', " ")
    );
}

fn table(chat: &mut Chat, effort: Effort) {
    // Second question in a chat.
    chat.new_chat();
    let _ = chat.ask("What is the capital of Norway?", effort, Stop::Never);
    let reply = chat.ask("And of Sweden?", effort, Stop::Never);
    line("second_question", effort, &reply);

    // Second question after a long answer.
    chat.new_chat();
    let _ = chat.ask("Write about 120 words about the sea.", effort, Stop::Never);
    let reply = chat.ask("What did you just write about? Three words.", effort, Stop::Never);
    line("after_long_answer", effort, &reply);

    // Go on after a tool result.
    chat.new_chat();
    let call = chat.ask("Use the read_file tool on notes.txt and count the eggs it lists.", effort, Stop::Never);
    let parsed = tools::parse(&call.source, true);
    if parsed.calls.is_empty() {
        println!("CASE go_on_tool            effort={effort:?} no tool call produced");
    } else {
        let mut activities: Vec<Activity> = parsed.calls.into_iter().map(Activity::new).collect();
        for activity in &mut activities {
            activity.state = State::Done;
            activity.result = "Shopping list:\n- milk\n- 12 eggs\n- bread".to_owned();
        }
        chat.messages.push(Message {
            from_user: false,
            source: call.source.clone(),
            text: parsed.text.clone(),
            thinking: call.thinking.clone(),
            tools: activities,
            ..Default::default()
        });
        chat.model.go_on(&chat.messages, Path::new(""), effort);
        let reply = chat.listen(Stop::Never);
        line("go_on_tool", effort, &reply);
    }

    // The last question edited and sent again.
    chat.new_chat();
    let _ = chat.ask("What is the capital of Norway?", effort, Stop::Never);
    let _ = chat.ask("Name a river in France.", effort, Stop::Never);
    chat.messages.pop();
    if let Some(last) = chat.messages.last_mut() {
        last.text = "Name a mountain in France.".to_owned();
    }
    chat.start(effort);
    let reply = chat.listen(Stop::Never);
    line("last_question_edited", effort, &reply);

    // An earlier question edited: everything from there on.
    chat.new_chat();
    for question in ["What is the capital of Norway?", "Name a river in France.", "Name a colour."] {
        let _ = chat.ask(question, effort, Stop::Never);
    }
    chat.messages[0].text = "What is the capital of Denmark?".to_owned();
    chat.start(effort);
    let reply = chat.listen(Stop::Never);
    line("earlier_question_edited", effort, &reply);

    // A new chat, same thinking setting.
    chat.new_chat();
    let _ = chat.ask("What is the capital of Norway?", effort, Stop::Never);
    chat.new_chat();
    let reply = chat.ask("Name one river in France.", effort, Stop::Never);
    line("new_chat_same", effort, &reply);

    // A new chat, other thinking setting.
    chat.new_chat();
    let other = if effort == Effort::Off { Effort::High } else { Effort::Off };
    let _ = chat.ask("What is the capital of Norway?", other, Stop::Never);
    chat.new_chat();
    let reply = chat.ask("Name one river in France.", effort, Stop::Never);
    line("new_chat_other", effort, &reply);

    // Back to the first chat after another one.
    chat.new_chat();
    let _ = chat.ask("What is the capital of Norway?", effort, Stop::Never);
    let _ = chat.ask("Name a river in France.", effort, Stop::Never);
    let first_chat = chat.messages.clone();
    chat.new_chat();
    let _ = chat.ask("Name a colour.", effort, Stop::Never);
    chat.messages = first_chat;
    chat.messages.push(Message::user("And now?"));
    chat.start(effort);
    let reply = chat.listen(Stop::Never);
    line("back_to_first_chat", effort, &reply);

    // An answer stopped while thinking (only with thinking on).
    if effort == Effort::Off {
        println!("CASE stopped_thinking        effort=Off new=  n/a (no thoughts)");
    } else {
        chat.new_chat();
        let _ = chat.ask("How many numbers from 1 to 30 can be divided by 3 or 5? Answer with the number.", effort, Stop::Thinking);
        let reply = chat.ask("Never mind. What is 2 + 2? Only the number.", effort, Stop::Never);
        line("stopped_thinking", effort, &reply);
    }

    // An answer stopped in the middle of the text.
    chat.new_chat();
    let _ = chat.ask("Write about 200 words about rivers.", effort, Stop::Writing);
    let reply = chat.ask("What did you begin to write about? One word.", effort, Stop::Never);
    line("stopped_text", effort, &reply);

    // An answer that ended because of `predict`.
    chat.new_chat();
    let _ = chat.ask("Write about 1000 words about mountains.", effort, Stop::Never);
    let reply = chat.ask("What did you begin to write about? One word.", effort, Stop::Never);
    line("ended_by_predict", effort, &reply);
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn reads_only_what_is_new() {
    let mut chat = Chat { model: Connection::open(Box::new(Strata::beside_program())), messages: Vec::new() };
    for effort in [Effort::Off, Effort::High] {
        table(&mut chat, effort);
    }

    // Five questions, then "What did I ask first?".
    chat.new_chat();
    let questions = [
        "What is the capital of Sweden?",
        "Name a river in France.",
        "What is 2 + 2?",
        "Name a colour.",
        "Name a fruit.",
    ];
    for question in questions {
        let _ = chat.ask(question, Effort::Off, Stop::Never);
    }
    let reply = chat.ask("What did I ask first? Answer in a few words.", Effort::Off, Stop::Never);
    println!("FIVE first asked: {:?}", reply.text);
    let lower = reply.text.to_lowercase();
    assert!(lower.contains("sweden") || lower.contains("capital"), "answer was {:?}", reply.text);
    chat.model.close();
}
