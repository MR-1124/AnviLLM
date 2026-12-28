//! A long file that the model sends in parts. Nothing is saved until the last one.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::change::{plan, Change};
use crate::tools::Call;

const MOST_BYTES: usize = 2 * 1024 * 1024;
/// Follows the reason when a part could not be used.
const KEPT: &str = "The earlier parts are kept. Send this part again, or part cancel to start over.";

#[derive(Default)]
pub struct Parts {
    files: HashMap<(PathBuf, String), Unfinished>,
}

#[derive(Clone)]
struct Unfinished {
    mode: String,
    text: String,
}

/// What a `write_file` call with a part means.
pub enum Step {
    /// Kept for later, or thrown away. This is what the model reads.
    Noted(String),
    Finished(Change),
}

impl Parts {
    pub fn forget(&mut self) {
        self.files.clear();
    }

    /// Whether earlier parts are waiting for more.
    pub fn has(&self, key: &(PathBuf, String)) -> bool {
        self.files.contains_key(key)
    }

    /// The whole file was saved, or not. Only then are its parts let go. Gives what the model reads.
    pub fn end(&mut self, key: &(PathBuf, String), saved: bool, answer: String) -> String {
        if saved {
            self.files.remove(key);
        }
        if self.has(key) { format!("{answer} {KEPT}") } else { answer }
    }

    /// What the call would do, without doing it.
    pub fn look(&self, call: &Call, folder: &Path) -> Result<Step, String> {
        let mut copy = Self::default();
        let key = key(call, folder);
        copy.files.extend(self.files.get(&key).cloned().map(|file| (key, file)));
        copy.take(call, folder)
    }

    pub fn take(&mut self, call: &Call, folder: &Path) -> Result<Step, String> {
        let key = key(call, folder);
        let part = call.get("part").unwrap_or_default().trim();
        if part == "cancel" {
            let known = self.files.remove(&key).is_some();
            let answer = if known { "The parts are thrown away." } else { "There were no parts." };
            return Ok(Step::Noted(answer.to_owned()));
        }
        if !["more", "last"].contains(&part) {
            return Err("part must be more, last or cancel.".to_owned());
        }
        let earlier = self.files.get(&key).cloned();
        let kept = |reason: String| if earlier.is_some() { format!("{reason} {KEPT}") } else { reason };
        let asked = call.get("mode").map(str::trim);
        let mut file = earlier.clone().unwrap_or_else(|| Unfinished {
            mode: asked.unwrap_or("create").to_owned(),
            text: String::new(),
        });
        if !file.text.is_empty() {
            file.text.push('\n');
        }
        file.text.push_str(call.get("content").unwrap_or_default());
        if file.text.len() > MOST_BYTES {
            return Err(kept("The file would get larger than 2 MB.".to_owned()));
        }
        // Checked for every part, so a wrong path or mode doesn't come up after the last one.
        let mut change = plan(call, folder, Some((&file.mode, &file.text)));
        // The first part decides the mode, unless it no longer works.
        if let (Err(_), Some(mode)) = (&change, asked.filter(|mode| *mode != file.mode)) {
            file.mode = mode.to_owned();
            change = plan(call, folder, Some((&file.mode, &file.text)));
        }
        let change = change.map_err(kept)?;
        if part == "last" {
            return Ok(Step::Finished(change));
        }
        let lines = file.text.lines().count();
        self.files.insert(key, file);
        Ok(Step::Noted(format!("Kept, {lines} lines so far. Nothing is saved yet. Send the next part.")))
    }
}

/// One name for every way to write the same path.
pub fn key(call: &Call, folder: &Path) -> (PathBuf, String) {
    let path = call.get("path").unwrap_or_default();
    // Elsewhere a.txt and A.txt are two files.
    let path = if cfg!(windows) { path.to_lowercase() } else { path.to_owned() };
    let parts: Vec<_> = path.split(['/', '\\']).filter(|part| !part.is_empty() && *part != ".").collect();
    (folder.to_owned(), parts.join("/"))
}
