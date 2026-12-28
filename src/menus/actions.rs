//! What the entries of the menus do.

use std::rc::Rc;

use super::{set_effort, skills, toggle, Kind};
use crate::app::{Shared, Timers};
use crate::brain_panel::toggle_brain;
use crate::conversation::{delete_chat, new_chat, refresh, toggle_thinking};
use crate::effort::Effort;
use crate::tidy::Moment;
use crate::tools::Mode;
use crate::{about, attaching, cloud, exchange, notes, notify, projects, renaming, save_chat, settings, status, tooling, unloading, AppWindow};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    About,
    AddFiles,
    Brain,
    ChooseFolder,
    Close,
    /// Settings of a cloud model, or of a new one.
    CloudSettings(Option<usize>),
    Commands,
    CopyAnswer,
    DeleteChat(usize),
    Effort(Effort),
    /// One of the groups in the window's own menu, by its place.
    Group(usize),
    MakeRoom,
    Mode(Mode),
    /// The menu to pick one.
    Modes,
    Model,
    NewChat,
    NewProject,
    Notes,
    Notifications,
    OpenFolder,
    Quit,
    Rename(usize),
    RemoveProject { project: usize, delete_chats: bool },
    /// As a file, by its place in the list.
    SaveChat(usize),
    /// The same for the one on screen.
    SaveThisChat,
    Search,
    /// The settings of the program.
    Settings,
    /// The whole chat may go to the cloud service.
    SendAll,
    /// The message starts a new chat, and the old one stays here.
    SendInNewChat,
    Shortcuts,
    Sidebar,
    /// One that is switched on, by its place.
    Skill(usize),
    Skills,
    Thoughts,
    /// Take the model on this computer out of the memory, or load it again.
    Unload,
    /// A cloud model by its place in the list, or the one on this computer.
    UseModel(Option<usize>),
}

pub fn run(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, action: Action) {
    match action {
        Action::About => about::open(ui, app),
        Action::AddFiles => attaching::choose(ui, app),
        Action::Brain => toggle_brain(ui, app, timers),
        Action::ChooseFolder if app.borrow().in_project() => projects::change_folder(ui, app),
        Action::ChooseFolder | Action::NewProject => projects::new_project(ui, app, timers),
        Action::Close | Action::Group(_) => {}
        Action::CloudSettings(model) => cloud::settings::open(ui, app, model),
        Action::Commands => {
            ui.invoke_put_text("/".into());
            toggle(ui, app, Kind::Commands);
        }
        Action::CopyAnswer => copy_answer(ui, app),
        Action::DeleteChat(chat) => delete_chat(ui, app, timers, chat),
        Action::Effort(effort) => set_effort(ui, app, effort),
        Action::MakeRoom => make_room(ui, app),
        Action::Mode(mode) => tooling::set_mode(ui, app, mode),
        Action::Modes => toggle(ui, app, Kind::Mode),
        Action::Model => toggle(ui, app, Kind::Model),
        Action::NewChat => new_chat(ui, app, timers, None),
        Action::Notes => notes::switch(ui, app, None),
        Action::Notifications => notify::switch(ui, app),
        Action::OpenFolder => open_folder(ui, app),
        // The same as the close button.
        Action::Quit => ui.invoke_close_window(),
        Action::Rename(chat) => renaming::start(ui, app, chat),
        Action::RemoveProject { project, delete_chats } => {
            projects::remove(ui, app, project, delete_chats);
        }
        Action::SaveChat(chat) => save_chat::choose(ui, app, chat),
        Action::SaveThisChat => {
            let chat = app.borrow().current;
            save_chat::choose(ui, app, chat);
        }
        Action::Search => ui.invoke_start_search(),
        Action::SendAll => cloud::send_all(ui, app, timers),
        Action::SendInNewChat => cloud::send_in_new_chat(ui, app, timers),
        Action::Settings => settings::open(ui, app),
        Action::Shortcuts => toggle(ui, app, Kind::Shortcuts),
        Action::Sidebar => ui.set_sidebar_open(!ui.get_sidebar_open()),
        Action::Skill(at) => drop(skills::pick(ui, app, at)),
        Action::Skills => toggle(ui, app, Kind::Skills),
        Action::Thoughts => toggle_thinking(ui, app),
        Action::Unload => unloading::press(ui, app, timers),
        Action::UseModel(model) => cloud::use_model(ui, app, timers, model),
    }
}

/// `/file` with a path. The path may be in quotes and may start in the chat's folder.
pub fn add_files(ui: &AppWindow, app: &Shared, path: &str) {
    let path = std::path::Path::new(path.trim().trim_matches('"'));
    let folder = app.borrow().folder().unwrap_or_default();
    attaching::add_file(ui, app, folder.join(path));
}

pub fn say(ui: &AppWindow, app: &Shared, text: &str) {
    app.borrow_mut().notice = Some(text.to_owned());
    status::refresh(ui, app);
}

fn copy_answer(ui: &AppWindow, app: &Shared) {
    let answer = {
        let app = app.borrow();
        let messages = &app.chats[app.current].messages;
        let last = messages.iter().rposition(|message| !message.from_user && !message.text.is_empty());
        last.map(|last| exchange::answer(messages, last))
    };
    match answer {
        Some(answer) => {
            ui.invoke_copy_text(answer.into());
            say(ui, app, "Copied the last answer");
        }
        None => say(ui, app, "There is no answer to copy yet"),
    }
}

fn make_room(ui: &AppWindow, app: &Shared) {
    if app.borrow().busy {
        say(ui, app, "Wait until the reply is done, then make room");
        return;
    }
    let done = {
        let app = &mut *app.borrow_mut();
        let done = app.make_room(Moment::Asked);
        app.transcript.update(&app.chats[app.current].messages, false);
        if done {
            app.save_chat();
            app.read_ahead();
        }
        done
    };
    refresh(ui, app);
    if !done {
        say(ui, app, "There are no old tool results or thoughts to leave out");
    }
}

/// Show the folder where the tools of this chat work.
fn open_folder(ui: &AppWindow, app: &Shared) {
    let Some(folder) = app.borrow().folder() else {
        say(ui, app, "This project has no folder yet");
        return;
    };
    if !app.borrow().in_project() {
        let _ = std::fs::create_dir_all(&folder);
    }
    if let Err(problem) = show_folder(&folder) {
        say(ui, app, &problem);
    }
}

/// In the system's program for files.
pub fn show_folder(folder: &std::path::Path) -> Result<(), String> {
    let program = if cfg!(windows) { "explorer" } else { "xdg-open" };
    let started = std::process::Command::new(program).arg(folder).spawn();
    started.map(drop).map_err(|error| format!("The folder could not be opened: {error}"))
}
