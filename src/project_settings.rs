//! The settings of a project: its name, folder and instructions. Nothing changes until they are
//! saved.

use std::path::PathBuf;

use slint::ComponentHandle;

use crate::app::{App, Shared};
use crate::side_panel::refresh_sidebar;
use crate::instructions::{tokens, MOST_LETTERS};
use crate::projects::{choose_folder, show_folder};
use crate::{menus, status, AppWindow, ProjectSettings};

const LONGEST_NAME: usize = 60;

pub struct Open {
    /// Id of the project.
    project: String,
    folder: Option<PathBuf>,
    /// The user was told that closing throws changes away.
    warned: bool,
}

pub fn connect(ui: &AppWindow, app: &Shared) {
    let settings = ui.global::<ProjectSettings>();
    let (weak, of) = (ui.as_weak(), app.clone());
    settings.on_edited(move || edited(&weak.unwrap(), &of));
    let (weak, of) = (ui.as_weak(), app.clone());
    settings.on_change_folder(move || change_folder(&weak.unwrap(), &of));
    let (weak, of) = (ui.as_weak(), app.clone());
    settings.on_save(move || save(&weak.unwrap(), &of));
    let (weak, of) = (ui.as_weak(), app.clone());
    settings.on_cancel(move || close(&weak.unwrap(), &of));
    let (weak, of) = (ui.as_weak(), app.clone());
    settings.on_remove(move || {
        let index = open_project(&of.borrow());
        leave(&weak.unwrap(), &of);
        if let Some(index) = index {
            menus::ask_to_remove(&weak.unwrap(), &of, index);
        }
    });
}

/// The place of the project whose settings are open.
fn open_project(app: &App) -> Option<usize> {
    let open = app.settings.as_ref()?;
    app.projects.iter().position(|project| project.id == open.project)
}

pub fn open(ui: &AppWindow, app: &Shared, project: usize) {
    menus::close(ui, app);
    let settings = ui.global::<ProjectSettings>();
    {
        let app = &mut *app.borrow_mut();
        let Some(project) = app.projects.get(project) else {
            return;
        };
        settings.set_name(project.name.as_str().into());
        settings.set_instructions(project.instructions.as_str().into());
        let (id, folder) = (project.id.clone(), project.folder.clone());
        app.settings = Some(Open { project: id, folder, warned: false });
    }
    show(ui, app, "");
    settings.set_shown(true);
}

/// Bring the lines that Rust writes up to date.
fn show(ui: &AppWindow, app: &Shared, problem: &str) {
    let settings = ui.global::<ProjectSettings>();
    let app = app.borrow();
    let Some(open) = &app.settings else {
        return;
    };
    let folder = open.folder.as_ref().map(|folder| folder.display().to_string());
    settings.set_folder(folder.unwrap_or_else(|| "No folder yet".to_owned()).into());
    let written = settings.get_instructions();
    let too_long = written.chars().count() > MOST_LETTERS;
    settings.set_too_long(too_long);
    settings.set_length(match (tokens(&written), too_long) {
        (0, _) => "The model reads them in every chat of this project, starting with your next message.".into(),
        (count, false) => format!("About {count} tokens in every chat of this project, starting with your next message.").into(),
        (count, true) => {
            format!("Too long, with about {count} tokens. The limit is {}.", tokens(&"a".repeat(MOST_LETTERS))).into()
        }
    });
    settings.set_problem(problem.into());
}

fn edited(ui: &AppWindow, app: &Shared) {
    if let Some(open) = &mut app.borrow_mut().settings {
        open.warned = false;
    }
    show(ui, app, "");
}

fn change_folder(ui: &AppWindow, app: &Shared) {
    let own = app.clone();
    choose_folder(ui, app, move |ui, folder| {
        let app = own;
        let taken = {
            let app = app.borrow();
            app.owner_of(&folder, open_project(&app))
        };
        if let Some(name) = taken {
            show(ui, &app, &format!("That folder belongs to “{name}”"));
            return;
        }
        if let Some(open) = &mut app.borrow_mut().settings {
            open.folder = Some(folder);
            open.warned = false;
        }
        show(ui, &app, "");
    });
}

/// The folder should change while a tool may be waiting for permission to use the old one.
fn folder_is_in_use(app: &App) -> bool {
    let (Some(index), Some(open)) = (open_project(app), &app.settings) else {
        return false;
    };
    app.busy && app.chats[app.current].project == Some(index) && open.folder != app.projects[index].folder
}

pub fn save(ui: &AppWindow, app: &Shared) {
    let settings = ui.global::<ProjectSettings>();
    let name: String = settings.get_name().trim().chars().take(LONGEST_NAME).collect();
    if name.is_empty() || settings.get_too_long() {
        return;
    }
    let instructions = settings.get_instructions().trim().to_owned();
    if folder_is_in_use(&app.borrow()) {
        show(ui, app, "Stop the answer before you change the folder");
        return;
    }
    {
        let app = &mut *app.borrow_mut();
        let Some(index) = open_project(app) else {
            return;
        };
        let folder = app.settings.as_ref().and_then(|open| open.folder.clone());
        if folder != app.projects[index].folder {
            app.projects[index].folder = folder;
            if app.chats[app.current].project == Some(index) {
                // What was allowed in the old folder says nothing about the new one.
                app.tooling.approvals.forget();
            }
        }
        app.projects[index].name = name;
        if app.projects[index].instructions != instructions {
            app.projects[index].instructions = instructions;
            // The model has counted the old ones.
            for chat in app.chats.iter_mut().filter(|chat| chat.project == Some(index)) {
                chat.context = None;
            }
        }
        app.save_list();
    }
    leave(ui, app);
    show_folder(ui, app);
    refresh_sidebar(ui, app);
    status::refresh(ui, app);
}

/// Cancel, or Esc. Changes are only thrown away the second time.
pub fn close(ui: &AppWindow, app: &Shared) {
    let settings = ui.global::<ProjectSettings>();
    let changed = {
        let app = app.borrow();
        let project = open_project(&app).map(|index| &app.projects[index]);
        project.zip(app.settings.as_ref()).is_some_and(|(project, open)| {
            !open.warned
                && (settings.get_name() != project.name.as_str()
                    || settings.get_instructions() != project.instructions.as_str()
                    || open.folder != project.folder)
        })
    };
    if changed {
        if let Some(open) = &mut app.borrow_mut().settings {
            open.warned = true;
        }
        show(ui, app, "Not saved. Press Cancel again to discard your changes");
        return;
    }
    leave(ui, app);
}

fn leave(ui: &AppWindow, app: &Shared) {
    app.borrow_mut().settings = None;
    ui.global::<ProjectSettings>().set_shown(false);
    ui.invoke_focus_input();
}
