//! Projects and their folders on the disk.

use std::path::{Path, PathBuf};

use slint::ComponentHandle;

use crate::app::{App, Shared, Timers};
use crate::conversation::{new_chat, show_chat};
use crate::side_panel::refresh_sidebar;
use crate::storage::new_id;
use crate::{dialogs, menus, AppWindow};

pub struct Project {
    /// Name in the saved files.
    pub id: String,
    pub name: String,
    /// Shown with its chats in the sidebar.
    pub open: bool,
    /// Where its tools work. They can't leave it.
    pub folder: Option<PathBuf>,
    /// What the model should know in every chat of it.
    pub instructions: String,
}

impl App {
    pub fn in_project(&self) -> bool {
        self.chats[self.current].project.is_some()
    }

    /// Where the tools of the current chat work: the project's folder, or the sandbox folder
    /// for a chat without a project.
    pub fn folder(&self) -> Option<PathBuf> {
        self.folder_of(self.current)
    }

    pub fn folder_of(&self, chat: usize) -> Option<PathBuf> {
        match self.chats[chat].project {
            Some(project) => self.projects[project].folder.clone(),
            None => Some(sandbox()),
        }
    }
}

impl App {
    /// The name of the project that has this folder, apart from `except`. One folder is one project, or
    /// two chats could disagree about its files.
    pub fn owner_of(&self, folder: &Path, except: Option<usize>) -> Option<String> {
        let mut others = self.projects.iter().enumerate().filter(|(at, _)| Some(*at) != except);
        others.find(|(_, other)| other.folder.as_deref() == Some(folder)).map(|(_, other)| other.name.clone())
    }
}

/// The folder for chats without a project. It is in the user's own folder, so files that were
/// made there are easy to find. The tools create it when they need it.
fn sandbox() -> PathBuf {
    own_folder("sandbox")
}

/// A folder of AnviLLM in the user's own folder.
pub fn own_folder(name: &str) -> PathBuf {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    home.map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("AnviLLM").join(name)
}

/// The folder line beside the message box.
pub fn show_folder(ui: &AppWindow, app: &Shared) {
    let app = app.borrow();
    let in_project = app.in_project();
    let folder = app.folder();
    ui.set_folder_known(folder.is_some());
    ui.set_folder_can_change(in_project);
    ui.set_folder(match (&folder, in_project) {
        (_, false) => "Sandbox folder".into(),
        (Some(folder), _) => last_name(folder).into(),
        (None, _) => "Choose a folder".into(),
    });
    let path = folder.filter(|_| in_project);
    ui.set_folder_path(path.map(|path| path.display().to_string()).unwrap_or_default().into());
}

/// Ask for a folder and make a project of it.
pub fn new_project(ui: &AppWindow, app: &Shared, timers: &std::rc::Rc<Timers>) {
    let (own, timers) = (app.clone(), timers.clone());
    choose_folder(ui, app, move |ui, folder| {
        let app = own;
        let project = {
            let app = &mut *app.borrow_mut();
            // One folder is one project, or two chats could disagree about its files.
            let known =
                app.projects.iter().position(|project| project.folder.as_ref() == Some(&folder));
            known.unwrap_or_else(|| {
                let name = last_name(&folder);
                app.projects.push(Project {
                    id: new_id(),
                    name,
                    open: true,
                    folder: Some(folder),
                    instructions: String::new(),
                });
                app.save_list();
                app.projects.len() - 1
            })
        };
        new_chat(ui, &app, &timers, Some(project));
    });
}

/// Give the current chat's project another folder.
pub fn change_folder(ui: &AppWindow, app: &Shared) {
    let Some(project) = app.borrow().chats[app.borrow().current].project else {
        return;
    };
    let own = app.clone();
    choose_folder(ui, app, move |ui, folder| {
        let app = own;
        // A tool may be waiting for permission to use the old one.
        if app.borrow().busy {
            menus::say(ui, &app, "Stop the answer before you change the folder");
            return;
        }
        let taken = app.borrow().owner_of(&folder, Some(project));
        if let Some(name) = taken {
            menus::say(ui, &app, &format!("That folder belongs to “{name}”"));
            return;
        }
        {
            let app = &mut *app.borrow_mut();
            app.projects[project].folder = Some(folder);
            // What was allowed in the old folder says nothing about the new one.
            app.tooling.approvals.forget();
            app.save_list();
        }
        show_folder(ui, &app);
        refresh_sidebar(ui, &app);
    });
}

/// Take a project out of the sidebar. Its folder and the files in it stay as they are.
pub fn remove(ui: &AppWindow, app: &Shared, project: usize, delete_chats: bool) {
    let shown = app.borrow().chats[app.borrow().current].project == Some(project);
    if shown && app.borrow().busy {
        menus::say(ui, app, "Stop the answer before you remove the project");
        return;
    }
    app.borrow_mut().remove_project(project, delete_chats);
    if shown {
        // The chat works in the sandbox folder now, where nothing was allowed yet.
        app.borrow_mut().tooling.approvals.forget();
        let current = app.borrow().current;
        show_chat(ui, app, current);
    } else {
        refresh_sidebar(ui, app);
    }
}

impl App {
    fn remove_project(&mut self, project: usize, delete_chats: bool) {
        let current = self.chats[self.current].id.clone();
        if delete_chats {
            for index in (0..self.chats.len()).rev() {
                if self.chats[index].project == Some(project) {
                    self.delete_chat(index);
                }
            }
        }
        for chat in &mut self.chats {
            chat.project = match chat.project {
                Some(own) if own == project => None,
                // The projects after it move up by one.
                Some(own) if own > project => Some(own - 1),
                own => own,
            };
        }
        self.projects.remove(project);
        self.current = self.chats.iter().position(|chat| chat.id == current).unwrap_or(0);
        self.confirm_delete = None;
        self.save_list();
        self.sidebar.rebuild(&self.projects, &self.chats);
    }
}

fn last_name(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or(folder.as_os_str());
    name.to_string_lossy().into_owned()
}

pub fn choose_folder(ui: &AppWindow, app: &Shared, chosen: impl FnOnce(&AppWindow, PathBuf) + 'static) {
    if ui.get_choosing_folder() {
        return;
    }
    ui.set_choosing_folder(true);
    let answer = dialogs::folder(ui, app);
    let weak = ui.as_weak();
    let _ = slint::spawn_local(async move {
        let folder = answer.await;
        if let Some(ui) = weak.upgrade() {
            ui.set_choosing_folder(false);
            if let Some(folder) = folder {
                chosen(&ui, folder);
            }
            ui.invoke_focus_input();
        }
    });
}

#[cfg(test)]
mod tests {
    use crate::app::{build, Chat, Contents};

    #[test]
    fn a_folder_belongs_to_one_project() {
        let app = build(Default::default(), Contents::Examples { extra_chats: 0 });
        let app = &mut *app.borrow_mut();
        let folder = std::path::PathBuf::from("a");
        app.projects[1].folder = Some(folder.clone());
        assert_eq!(app.owner_of(&folder, Some(0)), Some(app.projects[1].name.clone()));
        assert_eq!(app.owner_of(&folder, Some(1)), None);
        app.model.close();
    }

    #[test]
    fn a_removed_project_leaves_the_others_as_they_were() {
        for delete_chats in [false, true] {
            let app = build(Default::default(), Contents::Examples { extra_chats: 0 });
            let app = &mut *app.borrow_mut();
            assert!(app.projects.len() >= 2, "the examples have projects");
            let last = app.projects.len() - 1;
            app.chats = [Some(0), Some(last), None, Some(0)].map(Chat::new).into();
            app.current = 1;
            let (current, name) = (app.chats[1].id.clone(), app.projects[last].name.clone());

            app.remove_project(0, delete_chats);
            let projects: Vec<_> = app.chats.iter().map(|chat| chat.project).collect();
            match delete_chats {
                true => assert_eq!(projects, [Some(last - 1), None]),
                false => assert_eq!(projects, [None, Some(last - 1), None, None]),
            }
            assert_eq!(app.projects[last - 1].name, name);
            assert_eq!(app.chats[app.current].id, current);
            app.model.close();
        }
    }
}
