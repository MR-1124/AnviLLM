//! The menu at the top left: a few groups, beside them what is in the one under the mouse, and
//! Settings, which has nothing beside it and opens at once.

use std::rc::Rc;

use slint::platform::Key;
use slint::{ComponentHandle, SharedString};

use super::actions::{self, Action};
use super::{close, entry, rows, Entry};
use crate::app::{App, Shared, Timers};
use crate::connecting::{on, Handles};
use crate::{AppWindow, OpenMenu};

const GROUPS: [&str; 4] = ["File", "Edit", "View", "Help"];

/// The open group.
pub struct Side {
    entries: Vec<Entry>,
    /// `None` until the mouse or the keys are in it.
    at: Option<usize>,
}

pub(super) fn groups() -> Vec<Entry> {
    let groups = GROUPS.iter().enumerate().map(|(group, name)| entry(name, "", Action::Group(group)));
    groups.chain([entry("Settings", "Ctrl+,", Action::Settings)]).collect()
}

/// Nothing for a line that is not a group.
fn inside(group: usize, app: &App) -> Vec<Entry> {
    let Some(name) = GROUPS.get(group) else {
        return Vec::new();
    };
    match *name {
        "File" => vec![
            entry("New chat", "Ctrl+N", Action::NewChat),
            entry("New project", "", Action::NewProject),
            entry("Add files or images", "Ctrl+U", Action::AddFiles),
            entry("Save chat as...", "/save", Action::SaveThisChat),
            entry("Open this chat's folder", "", Action::OpenFolder),
            entry("Quit", "/quit", Action::Quit),
        ],
        "Edit" => vec![
            entry("Copy the last answer", "/copy", Action::CopyAnswer),
            entry("Rename this chat", "F2", Action::Rename(app.current)),
            entry("Search chats", "Ctrl+K", Action::Search),
        ],
        "View" => vec![
            entry("Show or hide the sidebar", "", Action::Sidebar),
            entry("Show or hide the brain", "Ctrl+B", Action::Brain),
            entry("Show or hide thoughts", "Ctrl+T", Action::Thoughts),
            Entry { checked: app.notify.on, ..entry("Notifications", "", Action::Notifications) },
        ],
        _ => vec![
            entry("Keyboard shortcuts", "", Action::Shortcuts),
            entry("Commands", "/", Action::Commands),
            entry("About", "", Action::About),
        ],
    }
}

pub fn connect(to: &Handles) {
    on!(to.OpenMenu.on_point_side, |ui, app, timers, at| point(&ui, &app, Some(at as usize)));
    on!(to.OpenMenu.on_choose_side, |ui, app, timers, at| choose(&ui, &app, &timers, at as usize));
}

/// Show what is in a group. With the keys, the first line in it is ready for Enter.
pub fn open(ui: &AppWindow, app: &Shared, group: usize, with_keys: bool) {
    let entries = inside(group, &app.borrow());
    let view = ui.global::<OpenMenu>();
    view.set_side_rows(rows(&entries));
    view.set_at(group as i32);
    if let Some(menu) = &mut app.borrow_mut().menu {
        menu.at = group;
        menu.side = Some(Side { entries, at: None });
    }
    point(ui, app, (with_keys && group < GROUPS.len()).then_some(0));
}

fn point(ui: &AppWindow, app: &Shared, at: Option<usize>) {
    if let Some(side) = app.borrow_mut().menu.as_mut().and_then(|menu| menu.side.as_mut()) {
        side.at = at;
    }
    ui.global::<OpenMenu>().set_side_at(at.map_or(-1, |at| at as i32));
}

fn choose(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, at: usize) {
    let action = {
        let app = app.borrow();
        let side = app.menu.as_ref().and_then(|menu| menu.side.as_ref());
        side.and_then(|side| side.entries.get(at)?.action)
    };
    if let Some(action) = action {
        close(ui, app);
        ui.invoke_focus_input();
        actions::run(ui, app, timers, action);
    }
}

/// Left and right go between the groups and their lines. False for keys without a meaning here.
pub fn key(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, text: &SharedString) -> bool {
    let (group, side) = match &app.borrow().menu {
        Some(menu) => (menu.at, menu.side.as_ref().map(|side| (side.at, side.entries.len()))),
        None => return false,
    };
    let is = |key: Key| *text == SharedString::from(key);
    let step = if is(Key::DownArrow) { Some(1) } else { is(Key::UpArrow).then_some(-1) };
    let next = |at: usize, count: usize| step.map(|step| (at as i32 + step).rem_euclid(count as i32) as usize);
    match side {
        Some((Some(at), count)) => {
            if let Some(next) = next(at, count) {
                point(ui, app, Some(next));
            } else if is(Key::LeftArrow) || is(Key::Escape) {
                point(ui, app, None);
            } else if is(Key::Return) || is(Key::Tab) {
                choose(ui, app, timers, at);
            } else {
                return is(Key::RightArrow);
            }
        }
        side => {
            if let Some(next) = next(group, GROUPS.len() + 1) {
                match side {
                    Some(_) => open(ui, app, next, false),
                    None => super::point(ui, app, next),
                }
            } else if group == GROUPS.len() && (is(Key::Return) || is(Key::Tab)) {
                super::choose(ui, app, timers, group);
            } else if is(Key::RightArrow) || is(Key::Return) || is(Key::Tab) {
                open(ui, app, group, true);
            } else if is(Key::Escape) {
                close(ui, app);
            } else {
                return is(Key::LeftArrow);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{build, Contents};

    #[test]
    fn settings_is_in_the_first_menu_and_nowhere_else() {
        let app = build(Default::default(), Contents::Examples { extra_chats: 0 });
        let first = groups();
        assert_eq!(first.last().and_then(|entry| entry.action), Some(Action::Settings));
        for group in 0..GROUPS.len() {
            let entries = inside(group, &app.borrow());
            assert!(!entries.is_empty() && entries.iter().all(|entry| entry.action != Some(Action::Settings)));
        }
        // Settings opens no menu beside it.
        assert!(inside(GROUPS.len(), &app.borrow()).is_empty());
    }
}
