//! Loads a part of a file from Hugging Face. From RustingStrata's `src/hf.rs` (`get`, `local_name`,
//! `fnv`, `download`).

use std::io::Read;
use std::time::Duration;

pub enum Failed {
    /// Of the connection. Worth another try, and what has arrived stays.
    Connection(String),
    /// Another try would end the same way.
    ForGood(String),
}

/// With timeouts for a stalled connection, and room to keep `connections` open. No key and nothing about the user goes
/// along.
pub fn agent(url: &str, connections: usize) -> ureq::Agent {
    let s = Some(Duration::from_secs(20));
    ureq::Agent::config_builder().timeout_connect(s).timeout_recv_response(s).timeout_per_read(s)
        .max_idle_connections(2 * connections).max_idle_connections_per_host(connections)
        .user_agent("AnviLLM").https_only(url.starts_with("https:")).build().into()
}

/// The name a repo file is saved under: its last path component, if that is a plain .gguf file name. `\` (a separator
/// on Windows), `:` (a drive or stream on Windows) and control characters are refused.
#[cfg_attr(not(test), allow(dead_code))]
pub fn local_name(f: &str) -> Option<&str> {
    let n = f.rsplit('/').next()?;
    (n.ends_with(".gguf") && !n.starts_with('.') && !n.chars().any(|c| c == '\\' || c == ':' || c.is_control()))
        .then_some(n)
}

/// FNV-1a: a hash that stays the same across builds, for file names.
fn fnv(s: &str) -> u64 { s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) }

/// The .part name carries where the file is from, so a same-named file of another repo is not resumed.
pub fn part_name(name: &str, url: &str) -> String { format!("{name}.{:016x}.part", fnv(url)) }

/// Loads the bytes from `from` up to `end`, and hands them on in order. `take` says whether to go on. `Ok(false)` when it
/// didn't want to.
pub fn load(agent: &ureq::Agent, url: &str, from: u64, end: u64, take: &mut dyn FnMut(&[u8]) -> std::io::Result<bool>) -> Result<bool, Failed> {
    let range = format!("bytes={from}-{}", end - 1);
    let answer = agent.get(url).header("Range", range).call().map_err(|error| match error {
        // Gone, moved or not for everyone. Too many requests (429) and trouble there (5xx) pass.
        ureq::Error::StatusCode(code @ (400..=407 | 410 | 451)) => Failed::ForGood(format!("the server returned error {code}")),
        error => Failed::Connection(error.to_string()),
    })?;
    if answer.status() != 206 { return Err(Failed::ForGood("the server only sends whole files".to_owned())); }
    let (mut rd, mut buf, mut left) = (answer.into_body().into_reader(), vec![0; 1 << 18], end - from);
    while left > 0 {
        let n = rd.read(&mut buf).map_err(|error| Failed::Connection(error.to_string()))?;
        if n == 0 { return Err(Failed::Connection("the connection was closed too early".to_owned())); }
        let n = n.min(left.min(buf.len() as u64) as usize);
        left -= n as u64;
        if !take(&buf[..n]).map_err(|error| Failed::ForGood(format!("the file can't be written: {error}")))? { return Ok(false); }
    }
    Ok(true)
}
