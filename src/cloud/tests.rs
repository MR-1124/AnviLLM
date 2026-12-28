//! A made-up service on this computer. On Windows the same tests go through WinHTTP.

mod endless;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::key::Key;
use super::model::CloudModel;
use super::service::Service;
use super::models;
use super::seen::random_name;
use crate::effort::Effort;
use crate::engine::{Connection, News};
use crate::tools::{self, Activity};
use crate::transcript::Message;

pub(super) struct Heard {
    first: String,
    headers: String,
    body: Value,
}

/// Answers every request with the next of these, and tells what it was asked.
pub(super) fn serve(answers: Vec<(&'static str, Vec<String>)>) -> (String, Receiver<Heard>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let (tell, heard) = channel();
    std::thread::spawn(move || {
        for (status, pieces) in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = tell.send(hear(&stream));
            write!(stream, "HTTP/1.1 {status}\r\nConnection: close\r\n\r\n").unwrap();
            for piece in pieces {
                if stream.write_all(piece.as_bytes()).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    });
    (address, heard)
}

fn hear(stream: &TcpStream) -> Heard {
    let mut reader = BufReader::new(stream);
    let (mut first, mut headers) = (String::new(), String::new());
    reader.read_line(&mut first).unwrap();
    while !headers.ends_with("\r\n\r\n") && reader.read_line(&mut headers).unwrap() > 2 {}
    let headers = headers.to_lowercase();
    let length = headers.lines().find_map(|line| line.strip_prefix("content-length:")).map_or(0, |n| n.trim().parse().unwrap());
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    Heard { first, headers, body: serde_json::from_slice(&body).unwrap_or_default() }
}

pub(super) fn event(delta: Value, finish: Option<&str>) -> String {
    format!("data: {}\n\n", json!({ "choices": [{ "delta": delta, "finish_reason": finish }] }))
}

pub(super) fn cloud_model(address: &str) -> Box<CloudModel> {
    let service = Service::new(address, "deepseek/deepseek-v4.1-flash");
    Box::new(CloudModel::new(service, Key::read("key-123").ok()))
}

fn model(address: &str) -> Connection {
    let mut model = Connection::open(cloud_model(address));
    model.conversation = random_name();
    model
}

/// The next message of the model, or why there is none.
fn wait(model: &mut Connection) -> Result<Message, String> {
    wait_for(model, Duration::from_secs(20)).map(|(message, _)| message)
}

/// The next message, and how many pieces of text it came in.
pub(super) fn wait_for(model: &mut Connection, patience: Duration) -> Result<(Message, usize), String> {
    let (mut message, mut pieces, begin) = (Message::default(), 0, Instant::now());
    while begin.elapsed() < patience {
        for news in model.poll() {
            match news {
                News::Thinking(piece) => message.thinking += &piece,
                News::Text(piece) => {
                    pieces += 1;
                    message.source += &piece;
                }
                News::Failed(problem) => return Err(problem),
                News::Done(_) => {
                    let reply = tools::parse(&message.source, true);
                    message.text = reply.text;
                    message.tools = reply.calls.into_iter().map(Activity::new).collect();
                    return Ok((message, pieces));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no answer");
}

/// A model that reads code about thoughts writes the tags in its own.
#[test]
fn thoughts_may_quote_the_tag_that_ends_thoughts() {
    let pieces = ["The splitter looks for `</th", "ink>` and then ", "`<tool_call>`. \n", "\nFine."];
    let mut events: Vec<_> = pieces.iter().map(|text| event(json!({ "reasoning_content": text }), None)).collect();
    events.push(event(json!({ "content": "\nIt splits at `</think>`." }), Some("stop")));
    let (address, _heard) = serve(vec![("200 OK", events)]);
    let mut model = model(&address);
    model.start(&[Message::user("Check it")], Path::new(""), Effort::High);
    let answer = wait(&mut model).unwrap();
    assert_eq!(answer.thinking, pieces.concat());
    assert_eq!(answer.text, "It splits at `</think>`.");
    model.close();
}

#[test]
fn a_question_with_tools_goes_there_and_back() {
    let call = |index: u64, id: &str, text: &str| json!({ "tool_calls": [{ "index": index, "id": id,
        "function": { "name": "read_file", "arguments": text } }] });
    let more = |index: u64, text: &str| json!({ "tool_calls": [{ "index": index, "function": { "arguments": text } }] });
    let first = vec![
        ": wait\n\n".to_owned(),
        event(json!({ "role": "assistant", "reasoning_content": "Two files" }), None),
        event(json!({ "reasoning_content": " are needed." }), None),
        event(json!({ "content": "I'll look." }), None),
        event(call(0, "a", ""), None),
        event(more(0, "{\"path\":"), None),
        event(more(0, " \"one.rs\"}"), None),
        event(call(1, "b", "{\"path\": \"två.rs\"}"), Some("tool_calls")),
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":900,\"completion_tokens\":40}}\n\ndata: [DONE]\n\n".to_owned(),
    ];
    let second = vec![event(json!({ "content": "Both are empty." }), Some("stop")), "data: [DONE]\n\n".to_owned()];
    let (address, heard) = serve(vec![("200 OK", first), ("200 OK", second)]);
    let mut model = model(&address);
    let mut chat = vec![Message::user("What is in them?")];
    model.start(&chat, Path::new(""), Effort::High);
    let mut answer = wait(&mut model).unwrap();
    assert_eq!((answer.thinking.as_str(), answer.text.as_str()), ("Two files are needed.", "I'll look."));
    let paths: Vec<_> = answer.tools.iter().map(|tool| tool.call.as_ref().ok().unwrap().get("path").unwrap()).collect();
    assert_eq!(paths, ["one.rs", "två.rs"]);

    let asked = heard.recv().unwrap();
    assert!(asked.first.starts_with("POST /v1/chat/completions "), "{}", asked.first);
    assert!(asked.headers.contains("authorization: bearer key-123"));
    assert_eq!(asked.body["reasoning_effort"], "high");
    assert_eq!(asked.body["messages"][1]["content"], "What is in them?");
    assert!(asked.body["tools"].as_array().unwrap().len() > 5);

    for (tool, result) in answer.tools.iter_mut().zip(["first", "second"]) {
        tool.state = tools::State::Done;
        tool.result = result.to_owned();
    }
    chat.push(answer);
    model.go_on(&chat, Path::new(""), Effort::High);
    assert_eq!(wait(&mut model).unwrap().text, "Both are empty.");
    let sent = heard.recv().unwrap().body["messages"].clone();
    assert_eq!(sent[2]["reasoning_content"], "Two files are needed.");
    for (at, result) in ["first", "second"].into_iter().enumerate() {
        assert_eq!(sent[2]["tool_calls"][at]["id"], sent[3 + at]["tool_call_id"]);
        assert_eq!(sent[3 + at]["content"], result);
    }
    model.close();
}

#[test]
fn a_service_that_knows_less_is_asked_more_simply() {
    for says in [
        "Unknown parameter: reasoning_effort",
        // Command Code's words, which don't name the field.
        "Invalid option: expected one of \"off\"|\"low\"|\"medium\"|\"high\"|\"xhigh\"|\"max\"",
    ] {
        let refused = json!({ "error": { "message": says, "type": "invalid_request_error" } }).to_string();
        let answer = vec![event(json!({ "content": "Hi" }), Some("stop"))];
        let (address, heard) = serve(vec![("400 Bad Request", vec![refused]), ("200 OK", answer)]);
        let mut model = model(&address);
        model.start(&[Message::user("Hello")], Path::new(""), Effort::Low);
        assert_eq!(wait(&mut model).unwrap().text, "Hi");
        assert!(!model.disobeyed());
        assert_eq!(heard.recv().unwrap().body["reasoning_effort"], "low");
        let second = heard.recv().unwrap().body;
        assert!(second.get("reasoning_effort").is_none() && second.get("tools").is_some());
        model.close();
    }
}

#[test]
fn thoughts_that_nobody_asked_for_are_noticed() {
    let answer = vec![event(json!({ "reasoning_content": "Hm" }), None), event(json!({ "content": "Hi" }), Some("stop"))];
    let (address, _heard) = serve(vec![("200 OK", answer)]);
    let mut model = model(&address);
    model.start(&[Message::user("Hello")], Path::new(""), Effort::Off);
    assert_eq!(wait(&mut model).unwrap().text, "Hi");
    assert!(model.disobeyed());
    model.close();
}

#[test]
fn errors_are_said_plainly_and_the_window_goes_on() {
    let wrong = r#"{"error":{"message":"Bad key key-123","type":"authentication_error"}}"#.to_owned();
    let half = vec![event(json!({ "content": "Half an ans" }), None)];
    let (address, _heard) = serve(vec![("401 Unauthorized", vec![wrong]), ("200 OK", half), ("302 Found", Vec::new())]);
    let mut model = model(&address);
    let mut ask = || {
        model.start(&[Message::user("Hello")], Path::new(""), Effort::Low);
        wait(&mut model).err().unwrap()
    };
    let refused = ask();
    assert!(refused.contains("does not accept this API key") && !refused.contains("key-123"), "{refused}");
    assert!(ask().contains("cut off"));
    assert!(ask().contains("another address"));
    // Nobody listens there any more.
    assert!(ask().contains("127.0.0.1"));
    model.close();
}

#[test]
fn stop_ends_an_answer_at_once() {
    let slow: Vec<String> = (0..2_000).map(|at| event(json!({ "content": format!("{at} ") }), None)).collect();
    let (address, _heard) = serve(vec![("200 OK", slow), ("200 OK", vec![event(json!({ "content": "New" }), Some("stop"))])]);
    let mut model = model(&address);
    model.start(&[Message::user("Count")], Path::new(""), Effort::Low);
    while model.poll().is_empty() {
        std::thread::sleep(Duration::from_millis(5));
    }
    let begin = Instant::now();
    model.start(&[Message::user("Hello")], Path::new(""), Effort::Low);
    assert_eq!(wait(&mut model).unwrap().text, "New");
    assert!(begin.elapsed() < Duration::from_secs(4), "{:?}", begin.elapsed());
    model.close();
}

#[test]
fn a_service_names_its_models() {
    let list = json!({ "data": [{ "id": "deepseek/deepseek-v4.1-flash", "context_length": 1_048_576 }, { "id": "glm-5-2" }] });
    let (address, heard) = serve(vec![("200 OK", vec![list.to_string()])]);
    let service = Service::new(&address, "");
    let found = models::find(&service, Key::read("key-123").ok().as_ref()).unwrap();
    assert_eq!((found.len(), found[0].context, found[1].name.as_str()), (2, 1_048_576, "GLM 5 2"));
    let asked = heard.recv().unwrap();
    assert!(asked.first.starts_with("GET /v1/models ") && asked.headers.contains("bearer key-123"));
}
