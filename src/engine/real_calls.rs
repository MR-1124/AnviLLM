//! How often the real model makes a correct, readable call, for whichever engine is built in.
//! `cargo test ... real_calls -- --ignored --nocapture`, with what `real_limits.rs` needs.

use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use super::{chosen, Connection, News, State};
use crate::effort::Effort;
use crate::tools::{self, Call};
use crate::transcript::Message;

fn path(value: &str) -> String {
    value.trim().trim_matches(['"', '\'']).replace('\\', "/").trim_start_matches("./").trim_end_matches('/').to_lowercase()
}

fn has_path(call: &Call, want: &str) -> bool {
    call.get("path").is_some_and(|value| path(value) == want)
}

fn read_notes(call: &Call) -> bool {
    call.tool.name == "read_file" && has_path(call, "notes.txt")
}

fn list_src(call: &Call) -> bool {
    call.tool.name == "list_dir" && has_path(call, "src")
}

fn write_hello(call: &Call) -> bool {
    call.tool.name == "write_file"
        && has_path(call, "hello.txt")
        && call.get("content").is_some_and(|text| text.to_lowercase().contains("hello") && text.len() < 200)
}

fn edit_milk(call: &Call) -> bool {
    call.tool.name == "edit_file"
        && has_path(call, "notes.txt")
        && call.get("old_string").is_some_and(|text| text.to_lowercase().contains("milk"))
        && call.get("new_string").is_some_and(|text| text.to_lowercase().contains("oat"))
}

fn search_todo(call: &Call) -> bool {
    call.tool.name == "search_file" && call.get("pattern").is_some_and(|text| text.trim().eq_ignore_ascii_case("todo"))
}

fn outline_main(call: &Call) -> bool {
    call.tool.name == "get_file_outline" && has_path(call, "src/main.rs")
}

fn run_cargo_check(call: &Call) -> bool {
    call.tool.name == "run_command"
        && call.command().is_some_and(|words| {
            words.len() >= 2 && words[0].to_lowercase().ends_with("cargo") && words[1].eq_ignore_ascii_case("check")
        })
}

fn write_todo(call: &Call) -> bool {
    call.tool.name == "write_file"
        && has_path(call, "todo.txt")
        && call.get("content").is_some_and(|text| text.to_lowercase().contains("buy milk"))
}

fn read_twenty_lines(call: &Call) -> bool {
    call.tool.name == "read_file"
        && has_path(call, "readme.md")
        && call.get("limit").and_then(|text| text.trim().parse::<usize>().ok()) == Some(20)
}

fn verify_main(call: &Call) -> bool {
    call.tool.name == "verify_file" && has_path(call, "src/main.rs")
}

fn questions() -> Vec<(&'static str, &'static str, fn(&Call) -> bool)> {
    vec![
        ("Read notes.txt and tell me what it says.", "read_file", read_notes as fn(&Call) -> bool),
        ("List the contents of the src folder.", "list_dir", list_src),
        ("Create hello.txt with the text: hello", "write_file", write_hello),
        ("Use edit_file on notes.txt with old_string milk and new_string oat milk.", "edit_file", edit_milk),
        ("Search the project for TODO.", "search_file", search_todo),
        ("List the functions and types in src/main.rs.", "get_file_outline", outline_main),
        ("Run cargo check in the project.", "run_command", run_cargo_check),
        ("Create todo.txt with the line: buy milk", "write_file", write_todo),
        ("Read the first 20 lines of README.md.", "read_file", read_twenty_lines),
        ("Use verify_file to check src/main.rs for errors.", "verify_file", verify_main),
    ]
}

fn ready(model: &Connection) {
    loop {
        match model.state() {
            State::Loading(_) => sleep(Duration::from_millis(20)),
            State::Ready(_) => return,
            State::Failed(problem) => panic!("{problem}"),
            State::Unloading | State::Unloaded => unreachable!("nobody unloads it"),
        }
    }
}

fn ask(model: &mut Connection, question: &str) -> String {
    let messages = [Message::user(question)];
    model.start(&messages, Path::new(""), Effort::High);
    let mut source = String::new();
    loop {
        sleep(Duration::from_millis(20));
        for news in model.poll() {
            match news {
                News::Thinking(_) => {}
                News::Text(piece) => source += &piece,
                News::Done(_) => return source,
                News::Failed(problem) => panic!("{problem}"),
            }
        }
    }
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn calls_the_right_tool() {
    let mut model = Connection::open(chosen());
    ready(&model);
    let (mut right, mut wrong, mut unreadable, mut none) = (0, 0, 0, 0);
    for (question, want, check) in questions() {
        for run in 1..=3 {
            let source = ask(&mut model, question);
            let parsed = tools::parse(&source, true);
            let kind = if parsed.calls.is_empty() {
                none += 1;
                "none"
            } else {
                let matches = parsed.calls.iter().any(|call| call.as_ref().is_ok_and(|call| call.tool.name == want && check(call)));
                if matches {
                    right += 1;
                    "right"
                } else if parsed.calls.iter().any(|call| call.is_err()) {
                    unreadable += 1;
                    "unreadable"
                } else {
                    wrong += 1;
                    "wrong"
                }
            };
            println!("CALLS {:?} run {run}: {kind} | {question}", want);
            if kind != "right" {
                let detail = match parsed.calls.first() {
                    Some(Ok(call)) => format!("tool={} args={:?}", call.tool.name, call.arguments),
                    Some(Err(broken)) => format!("broken={:?}", broken.0),
                    None => "no call".to_owned(),
                };
                let short: String = source.trim().chars().take(240).collect();
                println!("CALLS detail {kind}: {detail} | {short}");
            }
        }
    }
    model.close();
    println!("CALLS SUMMARY {} right={right} wrong={wrong} unreadable={unreadable} none={none} of 30",
        if cfg!(feature = "strata") { "strata" } else { "llama" });
    assert_eq!(right + wrong + unreadable + none, 30);
}
