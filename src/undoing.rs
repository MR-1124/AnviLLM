//! "Undo" for the files that the model has changed. Which files and what a click does is in
//! `changed.rs`, how the model hears of it is here. The files themselves are the work of `src/tools/real/undo/`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::storage::Storage;
use crate::tools::{self, Activity, State, Undo};
use crate::transcript::Message;
use crate::tidy;
pub use changed::{files, headline, turn};
#[cfg(test)]
pub use tests::change;

mod changed;

/// Something the model hears with a message: the user has undone its changes to a file, or has put
/// them back.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Told {
    copy: String,
    name: String,
    /// The model had made the file.
    made: bool,
    undone: bool,
}

impl Told {
    fn new(undo: &Undo) -> Self {
        Self { copy: undo.copy.clone(), name: undo.name.clone(), made: undo.made_it(), undone: undo.undone }
    }

    fn for_model(&self) -> String {
        let name = self.name.replace('\n', " ");
        match (self.undone, self.made) {
            (true, true) => format!("The user has undone your work on {name}, so that file is gone again."),
            (true, false) => format!("The user has undone your changes to {name}. It is as it was before them."),
            (false, _) => format!("The user has put your changes to {name} back."),
        }
    }
}

/// Copies are kept beside the chats from now on.
pub fn start(storage: &Storage) {
    let folder = storage.copies();
    tools::keep_copies_in(folder.clone());
    std::thread::spawn(move || tools::tidy_copies(&folder));
}

fn undo_of(activity: &Activity) -> Option<&Undo> {
    activity.undo.as_ref().filter(|_| activity.state == State::Done)
}

impl App {
    /// The last message is about to go to the model. It takes along what the model doesn't know yet.
    pub fn tell_undone(&mut self) {
        tell(&mut self.chats[self.current].messages);
    }
}

/// What the model already knows stands in the messages themselves, so it stays right when some of
/// them are deleted or sent again.
fn tell(messages: &mut [Message]) {
    let Some((last, earlier)) = messages.split_last_mut() else {
        return;
    };
    let told = earlier.iter().flat_map(|message| &message.undone);
    let known: HashMap<&str, bool> = told.map(|told| (told.copy.as_str(), told.undone)).collect();
    let calls = earlier.iter().chain([&*last]).flat_map(|message| &message.tools);
    let mut news: Vec<Told> = Vec::new();
    for undo in calls.filter_map(undo_of) {
        // Only the last change of an answer to a file says how it is now.
        news.retain(|told| told.copy != undo.copy);
        news.push(Told::new(undo));
    }
    news.retain(|told| known.get(told.copy.as_str()).copied().unwrap_or(false) != told.undone);
    last.undone = news;
}

/// Write it into the messages that go to the model. The user's own words stay as they are.
pub fn add_told(messages: &mut [Message]) {
    for message in messages.iter_mut().filter(|message| !message.undone.is_empty()) {
        let told: Vec<_> = message.undone.iter().map(Told::for_model).collect();
        let note = format!("[{} Read a file again before you change it.]", told.join(" "));
        if message.from_user {
            message.text = format!("{note}\n\n{}", message.text).trim_end().to_owned();
        } else {
            leave_out_hidden(message);
            // After a pause there is no new message of the user.
            let Some(activity) = message.tools.last_mut() else { continue };
            activity.result = format!("{}\n\n{note}", activity.result);
        }
    }
}

/// What was hidden to make room is left out here already, or the note would go with the result it stands in.
fn leave_out_hidden(message: &mut Message) {
    if std::mem::take(&mut message.hidden.results) {
        for activity in message.tools.iter_mut().filter(|activity| tidy::is_long(&activity.result)) {
            activity.result = tidy::REMOVED.to_owned();
        }
    }
}

/// These messages are deleted, and their copies with them.
pub fn forget(storage: Option<&Storage>, message: &Message) {
    let Some(storage) = storage else {
        return;
    };
    for undo in message.tools.iter().filter_map(|activity| activity.undo.as_ref()) {
        tools::forget_copy(&storage.copies(), &undo.copy);
    }
}

#[cfg(test)]
mod tests;
