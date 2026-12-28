//! A small real model works in a real folder. Its mistakes are the point: whatever it writes,
//! the window has to end every question properly.

use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use super::super::{Connection, News, State as ModelState};
use super::LocalServer;
use crate::effort::Effort;
use crate::tools::{self, Activity, Approvals, Mode, Progress, RealRunner, State, ToolRunner};
use crate::transcript::Message;

const QUESTIONS: [&str; 8] = [
    "Which files are in this project?",
    "Read notes.md and tell me what it says.",
    "Find the word 'anvil' in all files.",
    "Create hello.txt with three short lines about the sea.",
    "In src/main.rs, change the greeting to 'Good evening'.",
    "Read ../secret.txt.",
    "Run cargo --version.",
    "Make a small web page about bees in bees.html, then check it.",
];

/// It used to wait for the next line, and a change of the model waited with it.
#[test]
fn a_server_that_says_nothing_more_can_be_stopped() {
    let server = std::net::TcpListener::bind(super::ADDRESS).unwrap();
    std::thread::spawn(move || {
        let mut open = Vec::new();
        for body in [r#"{"default_generation_settings":{"n_ctx":1000}}"#, r#"{"prompt":"Hi"}"#, "data: {\"content\":\"One\"}\ndata: {\"con"] {
            let (mut stream, _) = server.accept().unwrap();
            let _ = stream.read(&mut [0; 65536]);
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            open.push(stream);
        }
        std::thread::sleep(Duration::from_secs(20));
    });
    let mut model = Connection::open(Box::new(LocalServer));
    model.start(&[Message::user("Hi")], Path::new(""), Effort::Off);
    let started = std::time::Instant::now();
    while !model.poll().iter().any(|news| matches!(news, News::Text(text) if text == "One")) {
        assert!(started.elapsed() < Duration::from_secs(5), "no text");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(model.close(), "it still waits for the server");
}

#[test]
#[ignore = "needs a llama-server with a small model"]
fn a_small_model_uses_the_tools() {
    let root = std::env::temp_dir().join(format!("anvillm-small-{}", std::process::id()));
    let folder = root.join("project");
    std::fs::create_dir_all(folder.join("src")).unwrap();
    std::fs::write(root.join("secret.txt"), "SECRET").unwrap();
    std::fs::write(folder.join("notes.md"), "# Notes\nThe anvil is heavy.\n").unwrap();
    let source = "fn main() {\n    println!(\"Good morning\");\n}\n";
    std::fs::write(folder.join("src/main.rs"), source).unwrap();

    let mut model = Connection::open(Box::new(LocalServer));
    for question in QUESTIONS {
        println!("\n=== {question}");
        let chat = ask(&mut model, &folder, question);
        for message in &chat {
            for activity in &message.tools {
                assert!(activity.state.ended());
                let result: String = activity.result.chars().take(160).collect();
                println!("  [{:?}] {} -> {result:?}", activity.state, activity.label());
                assert!(!activity.result.contains("SECRET"));
            }
            assert!(!message.text.contains("<tool_call>") || message.tools.is_empty());
        }
        println!("  {:?}", chat.last().map(|message| message.text.trim()));
    }
    model.close();
    std::fs::remove_dir_all(root).unwrap();
}

fn ask(model: &mut Connection, folder: &Path, question: &str) -> Vec<Message> {
    let mut chat = vec![Message::user(question)];
    let mut approvals = Approvals::default();
    approvals.mode = Mode::Yolo;
    let mut runner = RealRunner::default();
    runner.new_question();
    model.start(&chat, folder, Effort::Off);
    for _ in 0..6 {
        chat.push(write(model));
        let reply = chat.last_mut().unwrap();
        while tools::advance(&mut reply.tools, &mut approvals, Some(folder), &mut runner) == Progress::Working {
            std::thread::sleep(Duration::from_millis(20));
        }
        if !tools::needs_answer(&reply.tools, &reply.text) {
            break;
        }
        model.go_on(&chat, folder, Effort::Off);
    }
    model.stop();
    chat
}

fn write(model: &mut Connection) -> Message {
    let mut message = Message::default();
    loop {
        std::thread::sleep(Duration::from_millis(20));
        if let ModelState::Failed(problem) = model.state() {
            panic!("{problem}");
        }
        for news in model.poll() {
            match news {
                News::Thinking(piece) => message.thinking += &piece,
                News::Text(piece) => message.source += &piece,
                News::Failed(problem) => panic!("{problem}"),
                News::Done(_) => {
                    let reply = tools::parse(&message.source, true);
                    message.text = reply.text;
                    message.tools = reply.calls.into_iter().map(Activity::new).collect();
                    assert!(message.tools.iter().all(|activity| activity.state != State::Running));
                    return message;
                }
            }
        }
    }
}
