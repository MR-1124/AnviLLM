use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use super::scripted::Scripted;
use super::*;
use crate::effort::{Effort, Offered};
use crate::script;
use crate::tidy::{Hidden, REMOVED};
use crate::tools::{self, Activity, State as CallState, DENIED};
use crate::transcript::Message;

mod ahead;
mod building;
mod efforts;
mod unloaded;

/// A model that a test holds in its hands: `run` is what it does.
struct Puppet<F>(F);

impl<F: FnOnce(Link) -> Result<(), String> + Send + 'static> Model for Puppet<F> {
    fn name(&self) -> String {
        "Puppet".to_owned()
    }

    fn run(self: Box<Self>, link: Link) -> Result<(), String> {
        (self.0)(link)
    }
}

const INFO: Info = Info { context_tokens: 100, pictures: false, efforts: Offered::ALL };

fn puppet(run: impl FnOnce(Link) -> Result<(), String> + Send + 'static) -> Connection {
    Connection::open(Box::new(Puppet(run)))
}

fn quick() -> Connection {
    let none = Duration::ZERO;
    Connection::open(Box::new(Scripted { loading: none, reading: none, token: none }))
}

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(10), "waited too long: {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[derive(Default, Debug)]
struct Answer {
    thinking: String,
    text: String,
    problem: Option<String>,
}

fn answer(model: &mut Connection) -> Answer {
    let mut answer = Answer::default();
    let mut ended = false;
    wait("an answer", || {
        for news in model.poll() {
            match news {
                News::Thinking(text) => answer.thinking += &text,
                News::Text(text) => answer.text += &text,
                News::Done(_) => ended = true,
                News::Failed(problem) => {
                    answer.problem = Some(problem);
                    ended = true;
                }
            }
        }
        ended
    });
    answer
}

fn ask(model: &mut Connection, chat: &[Message]) -> Answer {
    model.start(chat, Path::new("pictures"), Effort::High);
    answer(model)
}

/// A reply as the window keeps it.
fn reply(source: &str) -> Message {
    let parsed = tools::parse(source, true);
    let calls = parsed.calls.into_iter().map(Activity::new).collect();
    Message { text: parsed.text, source: source.to_owned(), tools: calls, ..Message::default() }
}

#[test]
fn prepared_replies_arrive_whole() {
    let mut model = quick();
    let got = ask(&mut model, &[Message::user("tell me about experts")]);
    let reply = script::reply_to("tell me about experts", 0);
    assert_eq!((got.thinking.as_str(), got.text.as_str()), (reply.thinking, reply.text));
    assert!(model.speed().contains("tokens at a simulated"));
    model.start(&[Message::user("experts")], Path::new(""), Effort::Off);
    assert_eq!(answer(&mut model).thinking, "");
}

#[test]
fn prepared_replies_follow_their_tools() {
    let mut model = quick();
    let mut chat = vec![Message::user("fix the test")];
    let first = ask(&mut model, &chat);
    let mut asked = reply(&first.text);
    assert!(!asked.tools.is_empty());
    for call in &mut asked.tools {
        (call.state, call.result) = (CallState::Denied, DENIED.to_owned());
    }
    chat.push(asked);
    model.go_on(&chat, Path::new(""), Effort::High);
    let next = script::reply_to("fix the test", 0).next.unwrap();
    assert_eq!(answer(&mut model).text, next.denied.text);
}

#[test]
fn messages_wait_until_the_model_is_loaded() {
    let (go, wait_for_go) = channel::<()>();
    let mut model = puppet(move |link| {
        assert!(link.loading()(0.5));
        wait_for_go.recv().unwrap();
        link.serve(INFO, |job| {
            job.write("Hi");
            Ok(Usage::default())
        });
        Ok(())
    });
    model.start(&[Message::user("Hello")], Path::new(""), Effort::High);
    wait("loading", || model.state() == State::Loading(Some(0.5)));
    assert!(model.poll().is_empty() && model.info().is_none());
    go.send(()).unwrap();
    assert_eq!(answer(&mut model).text, "Hi");
    assert_eq!(model.info(), Some(INFO));
}

#[test]
fn a_model_that_fails_says_why() {
    let mut model = puppet(|_| Err("No file".to_owned()));
    wait("the failure", || model.state() == State::Failed("No file".to_owned()));
    let got = ask(&mut model, &[Message::user("Hello")]);
    assert_eq!(got.problem.as_deref(), Some("No file"));

    // An error in one answer does not end the model.
    let mut count = 0;
    let mut model = puppet(move |link| {
        link.serve(INFO, |job| {
            count += 1;
            job.write("Part");
            if count == 1 { Err("Out of memory".to_owned()) } else { Ok(Usage::default()) }
        });
        Ok(())
    });
    let got = ask(&mut model, &[Message::user("Hello")]);
    assert_eq!((got.text.as_str(), got.problem.as_deref()), ("Part", Some("Out of memory")));
    assert_eq!(ask(&mut model, &[Message::user("Again")]).problem, None);
}

/// Writes until it is stopped, and reports when that happened.
fn endless(stopped: Sender<()>) -> Connection {
    puppet(move |link| {
        link.serve(INFO, |job| {
            while !job.stopped() {
                job.write("x");
                std::thread::sleep(Duration::from_millis(1));
            }
            job.write("too late");
            let _ = stopped.send(());
            Ok(Usage::default())
        });
        Ok(())
    })
}

fn wait_for(stopped: &Receiver<()>) {
    stopped.recv_timeout(Duration::from_secs(10)).expect("the model did not stop");
}

#[test]
fn stopping_ends_one_answer_and_nothing_of_it_reaches_the_next() {
    let (stopped, ended) = channel();
    let mut model = endless(stopped);
    model.start(&[Message::user("One")], Path::new(""), Effort::High);
    wait("text", || !model.poll().is_empty());
    model.stop();
    wait_for(&ended);
    assert!(model.poll().is_empty());
    // A new question while the old answer is still being written also stops that one.
    model.start(&[Message::user("Two")], Path::new(""), Effort::High);
    model.start(&[Message::user("Three")], Path::new(""), Effort::High);
    wait("text", || {
        model.poll().iter().any(|news| matches!(news, News::Text(text) if !text.contains("late")))
    });
}

#[test]
fn closing_ends_the_model_even_while_it_writes_or_loads() {
    let (stopped, ended) = channel();
    let mut model = endless(stopped);
    model.start(&[Message::user("One")], Path::new(""), Effort::High);
    wait("text", || !model.poll().is_empty());
    assert!(model.close());
    wait_for(&ended);
    assert!(matches!(model.state(), State::Failed(_)), "the thread has ended");

    let mut model = puppet(|link| {
        let loading = link.loading();
        while loading(0.1) {
            std::thread::sleep(Duration::from_millis(1));
        }
        Err("gave up".to_owned())
    });
    model.close();
    assert_eq!(model.state(), State::Failed("gave up".to_owned()));
}

#[test]
fn closing_does_not_wait_long_for_a_model_that_cannot_stop() {
    let (done, rest) = channel::<()>();
    let mut model = puppet(move |_link| {
        let _ = rest.recv();
        Ok(())
    });
    assert!(!model.close());
    drop(done);
}

#[test]
fn the_model_reads_calls_results_and_pictures() {
    let picture = crate::pictures::load(Path::new("nowhere"), "a1.png".to_owned());
    let look = Message { pictures: vec![picture], ..Message::user("Look") };
    let call = "<tool_call>\n<function=list_dir>\n<parameter=path>\n.\n</parameter>\n\
                </function>\n</tool_call>";
    let mut listed = reply(call);
    listed.tools[0].result = "src".to_owned();
    // The user stopped this one in the middle of a call.
    let cut = Message { tools: Vec::new(), ..reply("Wait. <tool_call>\n<func") };
    let chat = [look, listed, Message::default(), cut, Message::user("Go on")];
    let mut request = Request::new(&chat, Path::new("p"), Effort::Low);
    let turns: Vec<_> =
        request.turns.iter().map(|turn| (turn.role, turn.text.as_str())).collect();
    assert_eq!(
        turns,
        [
            (Role::User, "Look"),
            (Role::Assistant, call),
            (Role::Tool, "src"),
            (Role::Assistant, "Wait."),
            (Role::User, "Go on"),
        ]
    );
    assert_eq!(request.turns[0].pictures, [PathBuf::from("p").join("a1.png")]);
    // After tidying, a long result is only mentioned.
    let long = "x".repeat(500);
    let mut old = chat[1].clone();
    (old.tools[0].result, old.thinking) = (long, "Hm".to_owned());
    old.hidden = Hidden { results: true, thoughts: true };
    let turns = Request::new(&[old], Path::new("p"), Effort::Low).turns;
    assert_eq!((turns[0].text.as_str(), turns[0].thinking.as_str()), (call, ""));
    assert_eq!(turns[1].text, REMOVED);
    assert_eq!((request.describe_pictures(), request.describe_pictures()), (1, 0));
    assert!(request.turns[0].pictures.is_empty() && request.turns[0].text.ends_with("Look"));
    assert!(request.turns[0].text.contains("can't see"));
}

#[test]
fn every_tool_is_described_for_the_model() {
    let all: serde_json::Value = serde_json::from_str(&tools_json()).unwrap();
    assert_eq!(all.as_array().unwrap().len(), tools::offered().count());
    assert_eq!(all[0]["function"]["parameters"]["required"], serde_json::json!(["path"]));
    assert_eq!(all[0]["function"]["parameters"]["properties"]["limit"]["type"], "integer");
    // It is read before the first answer, so it should stay small.
    assert!(SYSTEM.len() + tools_json().len() < 4500);
}

#[test]
fn says_when_it_looks_at_a_picture() {
    let (go, waits) = channel::<()>();
    let mut model = puppet(move |link| {
        let looking = link.looking();
        link.serve(INFO, |job| {
            looking(true);
            waits.recv().unwrap();
            looking(false);
            waits.recv().unwrap();
            job.write("A cat.");
            Ok(Usage::default())
        });
        Ok(())
    });
    assert!(!model.looking());
    model.start(&[Message::user("Look")], Path::new(""), Effort::Off);
    wait("looking", || model.looking());
    go.send(()).unwrap();
    wait("the end of looking", || !model.looking());
    go.send(()).unwrap();
    assert_eq!(answer(&mut model).text, "A cat.");
}
