//! The menus of the lines in the sidebar: a chat, and the question before a project is removed.

use super::actions::Action;
use super::{entry, heading, show, Entry, Kind, Menu};
use crate::app::Shared;
use crate::AppWindow;

pub fn ask_to_remove(ui: &AppWindow, app: &Shared, project: usize) {
    let (name, chats) = {
        let app = app.borrow();
        let Some(found) = app.projects.get(project) else {
            return;
        };
        let chats = app.chats.iter().filter(|chat| chat.project == Some(project) && !chat.is_new());
        (found.name.clone(), chats.count())
    };
    let remove = |delete_chats| Action::RemoveProject { project, delete_chats };
    let mut entries = vec![
        heading(&format!("Remove “{name}” from AnviLLM?")),
        heading("The folder and its files are not touched."),
    ];
    // The harmless choice is first, so it is the one that Enter takes.
    if chats == 0 {
        entries.push(entry("Remove", "", remove(false)));
    } else {
        let all = if chats == 1 { "its chat".to_owned() } else { format!("its {chats} chats") };
        entries.push(entry(&format!("Remove, move {all} to Recents"), "", remove(false)));
        entries.push(entry(&format!("Remove and permanently delete {all}"), "", remove(true)));
    }
    entries.push(entry("Cancel", "", Action::Close));
    open(ui, app, 2, entries);
}

pub fn about_chat(ui: &AppWindow, app: &Shared, chat: usize) {
    let entries = vec![
        entry("Rename", "F2", Action::Rename(chat)),
        entry("Save chat as...", "", Action::SaveChat(chat)),
        // The line then asks before anything is gone.
        entry("Delete", "", Action::DeleteChat(chat)),
    ];
    open(ui, app, 0, entries);
}

fn open(ui: &AppWindow, app: &Shared, at: usize, entries: Vec<Entry>) {
    show(ui, app, Some(Menu { kind: Kind::Row, at, entries, side: None }));
    ui.invoke_focus_input();
}
