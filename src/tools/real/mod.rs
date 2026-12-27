//! The tools that really read, change and run things, inside the project's folder.
//!
//! Every call runs on a thread of its own. Permission was given before it gets here, but every
//! limit is checked here again.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use super::catalog::{OPEN_FILE, RUN_COMMAND, VERIFY_FILE};
use super::diff::compare;
use super::{Call, Line, Outcome, ToolRunner};
pub use launch::launch;
pub use open::find as find_to_open;
use change::{plan, Change, THERE_ALREADY};
pub use undo::{forget as forget_copy, is_kept, keep_in as keep_copies_in, tidy as tidy_copies, turn, Undo};
use parts::{key, Parts, Step};

mod change;
mod command;
mod edit;
mod inside;
mod instead;
mod launch;
mod look;
mod open;
mod outline;
mod page;
mod parts;
mod place;
mod process;
mod rules;
mod search;
#[cfg(test)]
mod tests;
mod text;
mod undo;
mod verify;
#[cfg(windows)]
mod windows_job;

#[derive(Default)]
pub struct RealRunner {
    running: Option<(Receiver<Outcome>, Arc<AtomicBool>)>,
    parts: Parts,
    /// The file in parts that is being saved. Its parts are kept until that has worked.
    finishing: Option<(PathBuf, String)>,
    /// Files that were refused early for this question. A model that writes the mode last could
    /// never replace a file if that happened every time.
    refused: HashSet<(PathBuf, String)>,
    /// The file as it was when the user was shown the change.
    shown: Option<(PathBuf, Option<String>)>,
    /// Where a test keeps its copies for undoing, in place of the window's folder.
    copies: Option<PathBuf>,
    /// The last change of this answer to each file.
    changed: HashMap<String, Undo>,
}

impl RealRunner {
    /// What a call would change, or `None` if it changes no file.
    fn change(&self, call: &Call, folder: &Path) -> Result<Option<Change>, String> {
        if !call.tool.changes_files {
            return Ok(None);
        }
        if call.get("part").is_none() {
            return plan(call, folder, None).map(Some);
        }
        Ok(match self.parts.look(call, folder)? {
            Step::Finished(change) => Some(change),
            Step::Noted(_) => None,
        })
    }

    fn run(&mut self, work: impl FnOnce(&AtomicBool) -> Result<String, String> + Send + 'static) {
        self.finish_with(move |cancel| outcome(work(cancel), Vec::new()));
    }

    fn finish_with(&mut self, work: impl FnOnce(&AtomicBool) -> Outcome + Send + 'static) {
        let (send, receive) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.running = Some((receive, cancel.clone()));
        std::thread::spawn(move || {
            let _ = send.send(work(&cancel));
        });
    }

    fn save(&mut self, change: Change) {
        let shown = self.shown.take().filter(|(path, _)| *path == change.place.path);
        if shown.is_some_and(|(_, before)| before.as_deref() != change.before()) {
            let reason = "The file changed while the user was deciding. Read it again.";
            return self.run(|_| Err(reason.to_owned()));
        }
        // The folder is only known once the chats are opened, which is after this runner is made.
        let copies = self.copies.clone().or_else(|| undo::folder().map(PathBuf::from));
        let last = self.changed.get(&change.place.name).cloned();
        self.finish_with(move |_| {
            let undo = undo::prepare(copies.as_deref(), &change, last);
            let result = change.save();
            let lines = if result.is_ok() { compare(change.old(), &change.new) } else { Vec::new() };
            let undo = undo.filter(|_| result.is_ok());
            Outcome { undo, ..outcome(result, lines) }
        });
    }
}

impl ToolRunner for RealRunner {
    fn preview(&mut self, call: &Call, folder: &Path) -> Result<Vec<Line>, String> {
        self.shown = None;
        let Some(change) = self.change(call, folder)? else {
            return Ok(Vec::new());
        };
        self.shown = Some((change.place.path.clone(), change.before().map(str::to_owned)));
        Ok(compare(change.old(), &change.new))
    }

    fn start(&mut self, call: &Call, folder: &Path) {
        if call.tool.changes_files {
            let step = match call.get("part") {
                Some(_) => self.parts.take(call, folder),
                None => plan(call, folder, None).map(Step::Finished),
            };
            return match step {
                Ok(Step::Finished(change)) => {
                    self.finishing = call.get("part").map(|_| key(call, folder));
                    self.save(change)
                }
                Ok(Step::Noted(answer)) => self.run(|_| Ok(answer)),
                Err(reason) => self.run(|_| Err(reason)),
            };
        }
        let (call, folder) = (call.clone(), folder.to_owned());
        self.run(move |cancel| match call.tool.name {
            "read_file" => look::read(&call, &folder),
            "list_dir" => look::list(&call, &folder),
            "search_file" => search::search(&call, &folder, cancel),
            "get_file_outline" => outline::outline(&call, &folder),
            VERIFY_FILE => verify::verify(&call, &folder, cancel),
            OPEN_FILE => open::open(&call, &folder),
            RUN_COMMAND => command::run(&call, &folder, cancel),
            name => Err(format!("{name} can't be used here.")),
        });
    }

    fn refuses(&mut self, call: &Call, folder: &Path) -> Option<String> {
        if call.get("part").is_some() || self.parts.has(&key(call, folder)) {
            return None;
        }
        let reason = plan(call, folder, None).err()?;
        if !reason.ends_with(THERE_ALREADY) || !self.refused.insert(key(call, folder)) {
            return None;
        }
        Some(format!(
            "{} is there already, so the call was stopped before its text. For a whole new version, \
             write mode replace before content. To change some of it, use edit_file.",
            call.get("path").unwrap_or_default()
        ))
    }

    fn poll(&mut self) -> Option<Outcome> {
        let (receive, _) = self.running.as_ref()?;
        let mut result = match receive.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => outcome(Err("The tool broke off.".to_owned()), Vec::new()),
        };
        if let Some(key) = self.finishing.take() {
            result.for_model = self.parts.end(&key, result.worked, result.for_model);
        }
        self.running = None;
        if let Some(undo) = &result.undo {
            self.changed.insert(undo.name.clone(), undo.clone());
        }
        Some(result)
    }

    fn cancel(&mut self) {
        self.finishing = None;
        if let Some((_, cancel)) = self.running.take() {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    fn new_question(&mut self) {
        self.parts.forget();
        self.refused.clear();
        self.changed.clear();
    }
}

fn outcome(result: Result<String, String>, changes: Vec<Line>) -> Outcome {
    let worked = result.is_ok();
    Outcome { worked, for_model: result.unwrap_or_else(|reason| reason), changes, undo: None }
}

/// A number the model may have left out.
fn number(call: &Call, name: &str) -> Result<Option<usize>, String> {
    let Some(value) = call.get(name).map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    value.parse().map(Some).map_err(|_| format!("{name} must be a whole number."))
}
