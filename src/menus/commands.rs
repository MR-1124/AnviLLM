//! Commands that start with a slash, typed in the message box.

use std::rc::Rc;

use super::actions::{self, Action};
use super::{close, entry, show, skills, Entry, Kind, Menu};
use crate::app::{App, Shared, Timers};
use crate::effort::Effort;
use crate::replying::start_reply;
use crate::{attaching, notes, status, waiting, AppWindow};

const COMMANDS: [(&str, &str, Action); 16] = [
    ("/file", "Add an image, text, PDF or Word file", Action::AddFiles),
    ("/new", "Start a new chat", Action::NewChat),
    ("/search", "Search chats", Action::Search),
    ("/rag", "Turn looking in my notes and earlier chats first on or off", Action::Notes),
    ("/model", "Choose the model, here or in the cloud", Action::Model),
    ("/effort", "Choose how long the model thinks", Action::Model),
    ("/mode", "Change when tools ask for permission", Action::Modes),
    ("/compact", "Leave out old tool results and thoughts", Action::MakeRoom),
    ("/copy", "Copy the last answer", Action::CopyAnswer),
    ("/save", "Save this chat as a file", Action::SaveThisChat),
    ("/folder", "Open this chat's folder", Action::OpenFolder),
    ("/think", "Show or hide thoughts", Action::Thoughts),
    ("/brain", "Show or hide the brain", Action::Brain),
    ("/settings", "Open the settings", Action::Settings),
    ("/help", "Show all keyboard shortcuts", Action::Shortcuts),
    ("/quit", "Save and close AnviLLM", Action::Quit),
];

pub(super) fn matching(typed: &str) -> Vec<Entry> {
    let typed = typed.to_lowercase();
    let fits = COMMANDS.iter().filter(|(name, _, _)| name.starts_with(&typed));
    fits.map(|&(name, help, action)| entry(name, help, action)).collect()
}

pub(super) fn entries(app: &App, typed: &str) -> Vec<Entry> {
    let mut all = matching(typed);
    all.extend(skills::matching(app, typed));
    all
}

/// The menu follows what is typed, as long as it can still become a command.
pub fn typed(ui: &AppWindow, app: &Shared, text: &str) {
    let entries = if text.starts_with('/') { entries(&app.borrow(), text) } else { Vec::new() };
    match entries.is_empty() {
        true => close(ui, app),
        false => show(ui, app, Some(Menu { kind: Kind::Commands, entries, at: 0, side: None })),
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Line<'a> {
    Message,
    Command(Action),
    File(&'a str),
    Notes(&'a str),
    Unknown(&'a str),
}

pub(super) fn read(text: &str) -> Line<'_> {
    let text = text.trim();
    let (name, argument) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let lower = name.to_lowercase();
    let known = COMMANDS.iter().find(|(command, _, _)| *command == lower);
    match (known.map(|(_, _, action)| *action), argument.trim()) {
        (Some(action), "") => Line::Command(action),
        (Some(Action::AddFiles), path) if !path.contains('\n') => Line::File(path),
        (Some(Action::Notes), folder) => Line::Notes(folder),
        (Some(Action::Model), level) => match Effort::ALL.into_iter().find(|effort| effort.label() == level) {
            Some(effort) => Line::Command(Action::Effort(effort)),
            None => Line::Unknown(text),
        },
        // A sentence or a path can start with a slash as well.
        (None, "") if is_command(name) => Line::Unknown(text),
        _ => Line::Message,
    }
}

/// A slash and letters only.
fn is_command(word: &str) -> bool {
    let letters = word.strip_prefix('/').unwrap_or_default();
    !letters.is_empty() && letters.bytes().all(|letter| letter.is_ascii_alphabetic())
}

/// Do what was typed: a command, or a message for the model.
pub fn send(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, text: &str) {
    close(ui, app);
    let line = read(text);
    if matches!(line, Line::Message | Line::Unknown(_)) {
        if skills::is_command(&app.borrow(), text) {
            return actions::run(ui, app, timers, Action::Skills);
        }
        match skills::typed(ui, app, text) {
            // The skill waits above the box for what is wanted with it.
            Some("") => return,
            Some(rest) => return send(ui, app, timers, rest),
            None => {}
        }
    }
    match line {
        Line::Message if attaching::hold(ui, app, text) => {}
        Line::Message if app.borrow().busy => waiting::keep(ui, app, text),
        Line::Message => start_reply(ui, app, timers, text),
        Line::Command(action) => actions::run(ui, app, timers, action),
        Line::File(path) => actions::add_files(ui, app, path),
        Line::Notes(folder) => notes::switch(ui, app, Some(folder)),
        Line::Unknown(line) => {
            ui.invoke_put_text(line.into());
            app.borrow_mut().notice = Some(format!("Unknown command {line}. Type / to see all commands"));
            status::refresh(ui, app);
        }
    }
}
