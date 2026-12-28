//! Talks to a llama-server on this computer. Only for trying the window out with a small real
//! model, for example on a computer without the right graphics card. Build with the feature
//! `local-server` and start the server first.

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{system, tools_json, Info, Job, Link, Model, Role, Usage};
use crate::effort::{Effort, Offered};

#[cfg(test)]
mod tests;

const ADDRESS: &str = "127.0.0.1:8099";
const MOST_TOKENS: usize = 3_000;
/// How often it looks whether the user has pressed stop.
const LOOK: Duration = Duration::from_millis(50);

pub struct LocalServer;

impl Model for LocalServer {
    fn name(&self) -> String {
        "Small test model".to_owned()
    }

    fn run(self: Box<Self>, link: Link) -> Result<(), String> {
        let about = ask("GET", "/props", None)?;
        let context = about["default_generation_settings"]["n_ctx"].as_u64();
        let context_tokens = context.ok_or("The server does not say its context size")? as usize;
        link.serve(Info { context_tokens, pictures: false, efforts: Offered::ALL }, answer);
        Ok(())
    }
}

fn answer(job: &Job) -> Result<Usage, String> {
    let mut messages = vec![json!({ "role": "system", "content": system() })];
    messages.extend(job.request.turns.iter().map(|turn| match turn.role {
        Role::User => json!({ "role": "user", "content": turn.text }),
        Role::Tool => json!({ "role": "tool", "content": turn.text }),
        Role::Assistant => json!({
            "role": "assistant", "content": turn.text, "reasoning_content": turn.thinking,
        }),
    }));
    let tools: Value = serde_json::from_str(&tools_json()).map_err(|error| error.to_string())?;
    let thinking = job.request.effort != Effort::Off;
    let filled = ask("POST", "/apply-template", Some(json!({
        "messages": messages,
        "tools": tools,
        "chat_template_kwargs": { "enable_thinking": thinking },
    })))?;
    let prompt = filled["prompt"].as_str().ok_or_else(|| format!("No prompt: {filled}"))?;
    job.starts_thinking(prompt.trim_end().ends_with("<think>"));

    let mut stream = send("POST", "/completion", Some(json!({
        "prompt": prompt, "stream": true, "return_progress": true, "n_predict": MOST_TOKENS,
        "temperature": 0.6, "top_p": 0.95, "top_k": 20, "cache_prompt": true,
    })))?;
    let mut started = None;
    let mut usage = Usage::default();
    let mut line = Vec::new();
    stream.get_ref().set_read_timeout(Some(LOOK)).map_err(|error| error.to_string())?;
    // Leaving early closes the connection, and the server then stops writing.
    while !job.stopped() {
        match stream.read_until(b'\n', &mut line) {
            Ok(0) => return Err("The server closed the connection".to_owned()),
            Ok(_) => {}
            // What has come of the line so far stays in it.
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => continue,
            Err(error) => return Err(error.to_string()),
        }
        let whole = String::from_utf8_lossy(&std::mem::take(&mut line)).into_owned();
        let line = whole.as_str();
        let Some(data) = line.strip_prefix("data: ") else {
            if line.starts_with("{\"error\"") {
                let error: Value = serde_json::from_str(line).unwrap_or_default();
                return Err(error["error"]["message"].as_str().unwrap_or(line).to_owned());
            }
            continue;
        };
        let piece: Value = serde_json::from_str(data).map_err(|error| error.to_string())?;
        if let Some(progress) = piece.get("prompt_progress") {
            let count = |name: &str| progress[name].as_u64().unwrap_or(0) as usize;
            job.reading(count("processed"), count("total"));
        }
        let text = piece["content"].as_str().unwrap_or_default();
        if !text.is_empty() {
            started.get_or_insert_with(Instant::now);
            usage.written += 1;
            job.write(text);
        }
        if piece["stop"] == true {
            let read = piece["tokens_evaluated"].as_u64().unwrap_or(0) as usize;
            usage.context = read + usage.written;
            break;
        }
    }
    usage.writing = started.map_or(Duration::ZERO, |started| started.elapsed());
    Ok(usage)
}

fn ask(method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
    let mut stream = send(method, path, body)?;
    let mut length = 0;
    let mut line = String::new();
    while stream.read_line(&mut line).map_err(|error| error.to_string())? > 2 {
        if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
        line.clear();
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).map_err(|error| error.to_string())?;
    serde_json::from_slice(&body).map_err(|error| error.to_string())
}

fn send(method: &str, path: &str, body: Option<Value>) -> Result<BufReader<TcpStream>, String> {
    let problem = |error| format!("No llama-server at {ADDRESS}: {error}");
    let body = body.map(|body| body.to_string()).unwrap_or_default();
    let mut stream = TcpStream::connect(ADDRESS).map_err(problem)?;
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {ADDRESS}\r\nConnection: close\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(format!("{head}{body}").as_bytes()).map_err(problem)?;
    Ok(BufReader::new(stream))
}
