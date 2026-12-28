//! Small MCP servers for the tests. Each is a test that does nothing until this same program is started
//! for it alone, so they work on every system. What the test program prints around them is a trial too:
//! real servers also write things there that are no messages.

use std::io::{BufRead, Write};

use serde_json::{json, Value};

use crate::mcp::server::Server;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Now,
    /// Says no to what it doesn't know, and wants the handshake.
    Before,
    /// Doesn't answer what it doesn't know.
    Quiet,
    /// Ends when the first message is no handshake.
    Strict,
}

pub fn server(name: &str, kind: &str) -> Server {
    let program = std::env::current_exe().unwrap();
    let test = format!("mcp::tests::fake::{kind}");
    let arguments = ["--ignored", "--exact", "--nocapture", "--test-threads=1", &test].map(str::to_owned);
    Server::new(name, program.to_str().unwrap(), arguments.to_vec())
}

macro_rules! fakes {
    ($($name:ident: $kind:expr,)*) => {$(
        #[test]
        #[ignore = "a server for the other tests"]
        fn $name() {
            // `cargo test -- --ignored` names no single test.
            if std::env::args().any(|word| word == "--exact") {
                serve($kind);
            }
        }
    )*};
}

fakes! { now: Kind::Now, before: Kind::Before, quiet: Kind::Quiet, strict: Kind::Strict, }

fn say(message: &Value) {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{message}").unwrap();
    out.flush().unwrap();
}

fn serve(kind: Kind) {
    println!("Fake server on stdio");
    eprintln!("fake: started");
    let mut greeted = false;
    for line in std::io::stdin().lock().lines() {
        let message: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let (method, id, params) = (message["method"].as_str().unwrap_or_default(), &message["id"], &message["params"]);
        let answer = |result: Value| say(&json!({ "jsonrpc": "2.0", "id": id, "result": result }));
        let refuse = |code: i64, text: &str| say(&json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": text } }));
        if kind == Kind::Now {
            let version = &params["_meta"]["io.modelcontextprotocol/protocolVersion"];
            assert!(id.is_null() || version == "2026-07-28", "every request says who asks: {message}");
        }
        match method {
            "server/discover" if kind == Kind::Now => {
                answer(json!({ "resultType": "complete", "supportedVersions": ["2026-07-28"], "capabilities": { "tools": {} } }));
            }
            "initialize" if kind != Kind::Now => {
                greeted = true;
                // An older one may ask before it answers.
                say(&json!({ "jsonrpc": "2.0", "id": "p1", "method": "ping" }));
                answer(json!({ "protocolVersion": "2025-06-18", "capabilities": { "tools": {} }, "serverInfo": { "name": "fake", "version": "1" } }));
            }
            _ if kind == Kind::Strict && !greeted => panic!("the first message has to be initialize"),
            "tools/list" => match params["cursor"].as_str() {
                None => answer(json!({ "tools": [tool("echo"), tool("where")], "nextCursor": "2" })),
                Some(_) => answer(json!({ "tools": [tool("other/things"), { "nameless": true }] })),
            },
            "tools/call" => call(params["name"].as_str().unwrap(), &params["arguments"], &answer, &refuse),
            _ if id.is_null() || message.get("method").is_none() => {}
            _ if kind == Kind::Quiet => {}
            _ => refuse(-32601, "Method not found"),
        }
    }
    eprintln!("fake: my input was closed");
}

fn tool(name: &str) -> Value {
    json!({ "name": name, "description": "For a test", "inputSchema": { "type": "object", "properties": { "text": { "type": "string" } } } })
}

fn call(name: &str, arguments: &Value, answer: &dyn Fn(Value), refuse: &dyn Fn(i64, &str)) {
    let text = |text: String| json!({ "content": [{ "type": "text", "text": text }] });
    match name {
        "echo" => answer(text(arguments.to_string())),
        "where" => answer(text(std::env::current_dir().unwrap().display().to_string())),
        "environment" => answer(text(std::env::vars().map(|(name, value)| format!("{name}={value}\n")).collect())),
        "refuses" => refuse(-32602, "Wrong arguments"),
        "fails" => answer(json!({ "content": [{ "type": "text", "text": "It broke" }], "isError": true })),
        "hangs" => {}
        "crashes" => {
            eprintln!("fake: out of cubes");
            std::process::exit(3);
        }
        "huge" => answer(text("x".repeat(17 * 1024 * 1024))),
        "chatty" => {
            for at in 0..5000 {
                say(&json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": { "progress": at } }));
                say(&json!({ "jsonrpc": "2.0", "id": 100_000 + at, "result": {} }));
            }
            answer(text("done".to_owned()));
        }
        #[cfg(unix)]
        "child" => {
            let child = std::process::Command::new("sleep").arg("300").spawn().unwrap();
            answer(text(child.id().to_string()));
        }
        _ => refuse(-32602, "Unknown tool"),
    }
}
