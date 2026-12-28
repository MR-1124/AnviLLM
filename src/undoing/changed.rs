//! The files that an answer has changed, and "Undo" for one or all of them.

use std::collections::HashSet;

use super::undo_of;
use crate::app::Shared;
use crate::conversation::refresh;
use crate::tools::{self, Undo};
use crate::transcript::Message;
use crate::{exchange, menus, AppWindow};

/// What an answer did to one file.
pub struct Changed {
    /// The file's name. When someone else changed it in the middle of the answer it is there
    /// more than once, and the part is added.
    pub label: String,
    pub undone: bool,
    name: String,
    /// The last change, as message and call.
    at: (usize, usize),
}

/// The files of the answer around this message, where nothing is written any more. Those whose old
/// version is no longer kept are left out.
pub fn files(messages: &[Message], message: usize) -> Vec<Changed> {
    let mut files: Vec<(&str, Changed)> = Vec::new();
    for number in exchange::around(messages, message) {
        for (call, activity) in messages[number].tools.iter().enumerate() {
            let Some(undo) = undo_of(activity).filter(|undo| tools::is_kept(&undo.copy)) else {
                continue;
            };
            // Only the last change says how the file is now.
            files.retain(|(copy, _)| *copy != undo.copy);
            let name = undo.name.clone();
            files.push((&undo.copy, Changed { label: name.clone(), undone: undo.undone, name, at: (number, call) }));
        }
    }
    let mut files: Vec<_> = files.into_iter().map(|(_, file)| file).collect();
    number_parts(&mut files);
    files
}

fn number_parts(files: &mut [Changed]) {
    let names: Vec<_> = files.iter().map(|file| file.name.clone()).collect();
    for (at, file) in files.iter_mut().enumerate() {
        if names.iter().filter(|name| **name == file.name).count() > 1 {
            let part = names[..=at].iter().filter(|name| **name == file.name).count();
            file.label = format!("{} · part {part}", file.name);
        }
    }
}

/// "8 files", or the name when there is only one.
fn what(files: &[Changed]) -> String {
    let names: HashSet<_> = files.iter().map(|file| &file.name).collect();
    match names.len() {
        1 => files[0].name.clone(),
        many => format!("{many} files"),
    }
}

/// "8 files changed · 2 undone"
pub fn headline(files: &[Changed]) -> String {
    let what = what(files);
    match files.iter().filter(|file| file.undone).count() {
        0 => format!("{what} changed"),
        all if all == files.len() => format!("{what} changed · undone"),
        some => format!("{what} changed · {some} undone"),
    }
}

/// The changes a click is about, in the order they have to be taken back or put back.
fn wanted(files: Vec<Changed>, file: Option<usize>) -> Vec<Changed> {
    if let Some(file) = file {
        return files.into_iter().nth(file).into_iter().collect();
    }
    let redo = files.iter().all(|file| file.undone);
    let mut wanted: Vec<_> = files.into_iter().filter(|file| file.undone == redo).collect();
    if !redo {
        // The newest first, because parts of one file build on each other.
        wanted.reverse();
    }
    wanted
}

fn said(undo: &Undo) -> String {
    match (undo.undone, undo.made_it()) {
        (true, true) => format!("{} was removed. Redo brings it back", undo.name),
        (true, false) => format!("{} is back to how it was before", undo.name),
        (false, _) => format!("The changes to {} were restored", undo.name),
    }
}

/// A click on "Undo" or "Redo" below an answer, for one file of its list or for all.
pub fn turn(ui: &AppWindow, app: &Shared, message: usize, file: Option<usize>) {
    let said = {
        let app = &mut *app.borrow_mut();
        let Some(folder) = app.folder() else {
            return;
        };
        let messages = &mut app.chats[app.current].messages;
        if message >= messages.len() {
            return;
        }
        if app.busy {
            "Wait until the answer is done before you undo".to_owned()
        } else {
            let wanted = wanted(files(messages, message), file);
            let mut problems = Vec::new();
            for file in &wanted {
                let undo = messages[file.at.0].tools[file.at.1].undo.as_mut();
                problems.extend(undo.and_then(|undo| tools::turn(undo, &folder).err()));
            }
            let said = match (wanted.as_slice(), problems.as_slice()) {
                ([], _) => return,
                ([_], [problem]) => problem.clone(),
                ([file], _) => {
                    let undo = messages[file.at.0].tools[file.at.1].undo.as_ref();
                    undo.map(said).unwrap_or_default()
                }
                (many, []) if many[0].undone => format!("The changes to {} were restored", what(many)),
                (many, []) => format!("Undone: {}, back to how it was before the answer", what(many)),
                // Files that work are turned, whatever happens to the others.
                (many, [problem, ..]) => format!("{} of {} could not be undone or redone: {problem}", problems.len(), many.len()),
            };
            app.transcript.update(messages, false);
            app.scroll.stay();
            app.save_chat();
            said
        }
    };
    menus::say(ui, app, &said);
    refresh(ui, app);
}
