//! The menus: slash commands, the plus beside the message box, the model, and the window's own.
//! They share one look, one set of keys and one list of actions.

use std::borrow::Cow;
use std::rc::Rc;

use slint::platform::Key;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::{Shared, Timers};
use crate::connecting::{on, Handles};
use crate::effort::{self, Effort};
use crate::{AppWindow, MenuRow, OpenMenu};

mod actions;
mod cloud;
mod commands;
mod context;
mod leaving;
mod modes;
mod rows;
mod skills;
#[cfg(test)]
mod tests;
mod window;

use actions::Action;
pub use actions::{say, show_folder};
pub use cloud::ask_before_sending;
pub use commands::{send, typed};
pub use leaving::leave_chat;
pub use modes::mode_changed;
pub use rows::{about_chat, ask_to_remove};

/// The numbers are the places in `ui/menu.slint`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Commands = 1,
    Add = 2,
    Model = 3,
    Window = 4,
    Shortcuts = 5,
    Row = 6,
    Context = 7,
    Cloud = 8,
    Mode = 9,
    Skills = 10,
}

#[derive(Default, PartialEq)]
struct Entry {
    text: String,
    hint: Cow<'static, str>,
    checked: bool,
    /// Leads out of this computer.
    cloud: bool,
    /// `None` for headings and other lines that do nothing.
    action: Option<Action>,
}

pub struct Menu {
    kind: Kind,
    entries: Vec<Entry>,
    at: usize,
    /// The second menu beside the window's own.
    side: Option<window::Side>,
}

fn entry(text: &str, hint: &'static str, action: Action) -> Entry {
    Entry { text: text.to_owned(), hint: hint.into(), action: Some(action), ..Entry::default() }
}

fn heading(text: &str) -> Entry {
    Entry { text: text.to_owned(), ..Entry::default() }
}

const SHORTCUTS: [(&str, &str); 17] = [
    ("Send", "Enter"),
    ("New line", "Shift+Enter"),
    ("Add files or images", "Ctrl+U"),
    ("Paste an image", "Ctrl+V"),
    ("Commands", "/"),
    ("Change when tools ask for permission", "Shift+Tab"),
    ("Allow a tool", "Ctrl+Enter"),
    ("Allow it for this chat", "Ctrl+Shift+Enter"),
    ("Deny a tool, or stop a reply", "Esc"),
    ("New chat", "Ctrl+N"),
    ("Rename this chat", "F2"),
    ("Search chats", "Ctrl+K"),
    ("Brain", "Ctrl+B"),
    ("Show thoughts", "Ctrl+T"),
    ("Settings", "Ctrl+,"),
    ("Scroll the chat", "Page Up, Page Down"),
    ("Previous or next neuron (brain open)", "Up, Down"),
];

impl Menu {
    fn new(kind: Kind, app: &Shared) -> Self {
        let app = app.borrow();
        let entries = match kind {
            Kind::Commands => commands::entries(&app, "/"),
            Kind::Skills => skills::entries(&app),
            Kind::Add => vec![
                entry("Add files or images", "Ctrl+U", Action::AddFiles),
                entry("Commands", "/", Action::Commands),
                entry("Choose a project folder", "", Action::ChooseFolder),
            ],
            Kind::Model => {
                let mut entries = cloud::models(&app);
                entries.push(heading("Thinking"));
                let offered = app.model.efforts();
                entries.extend(offered.iter().map(|effort| Entry {
                    checked: effort == offered.nearest(app.effort),
                    ..entry(effort.label(), effort.explanation(), Action::Effort(effort))
                }));
                entries
            }
            Kind::Window => window::groups(),
            Kind::Shortcuts => {
                let line = |(text, hint): (&str, &'static str)| Entry { hint: hint.into(), ..heading(text) };
                let mut entries = vec![heading("Keyboard shortcuts")];
                entries.extend(SHORTCUTS.map(line));
                entries
            }
            Kind::Context => context::entries(&app),
            Kind::Mode => modes::entries(&app),
            // Belong to one line of the sidebar or one message, see `rows.rs` and `cloud.rs`.
            Kind::Row | Kind::Cloud => Vec::new(),
        };
        let chosen = |entry: &Entry| matches!(entry.action, Some(Action::Effort(_) | Action::Mode(_))) && entry.checked;
        let first = |entry: &Entry| entry.action.is_some();
        let at = entries.iter().position(chosen).or(entries.iter().position(first));
        // Numbers are for looking. Enter should not do anything there.
        let at = if kind == Kind::Context { None } else { at };
        Self { kind, at: at.unwrap_or(0), entries, side: None }
    }

    fn step(&mut self, by: usize) {
        let count = self.entries.len();
        for _ in 0..count {
            self.at = (self.at + by) % count;
            if self.entries[self.at].action.is_some() {
                break;
            }
        }
    }
}

pub fn connect(to: &Handles) {
    window::connect(to);
    on!(to.OpenMenu.on_open_add, |ui, app, timers| toggle(&ui, &app, Kind::Add));
    on!(to.OpenMenu.on_open_model, |ui, app, timers| toggle(&ui, &app, Kind::Model));
    on!(to.OpenMenu.on_open_mode, |ui, app, timers| toggle(&ui, &app, Kind::Mode));
    on!(to.OpenMenu.on_open_window, |ui, app, timers| toggle(&ui, &app, Kind::Window));
    on!(to.on_say, |ui, app, timers, text| say(&ui, &app, &text));
    on!(to.OpenMenu.on_close, |ui, app, timers| close(&ui, &app));
    on!(to.OpenMenu.on_choose, |ui, app, timers, at| choose(&ui, &app, &timers, at as usize));
    on!(to.OpenMenu.on_point, |ui, app, timers, at| point(&ui, &app, at as usize));
    on!(to.OpenMenu.on_open_group, |ui, app, timers, at| window::open(&ui, &app, at as usize, false));
}

/// Open a menu, or close it when it is open already.
pub fn toggle(ui: &AppWindow, app: &Shared, kind: Kind) {
    let open = app.borrow().menu.as_ref().is_some_and(|menu| menu.kind == kind);
    let menu = (!open).then(|| Menu::new(kind, app));
    show(ui, app, menu);
    ui.invoke_focus_input();
}

pub fn close(ui: &AppWindow, app: &Shared) {
    show(ui, app, None);
}

fn rows(entries: &[Entry]) -> ModelRc<MenuRow> {
    let rows = entries.iter().map(|entry| MenuRow {
        text: entry.text.as_str().into(),
        hint: entry.hint.as_ref().into(),
        checked: entry.checked,
        cloud: entry.cloud,
        active: entry.action.is_some(),
        heading: entry.action.is_none() && entry.hint.is_empty(),
    });
    ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}

fn show(ui: &AppWindow, app: &Shared, menu: Option<Menu>) {
    app.borrow_mut().menu = menu;
    let app = app.borrow();
    let Some(menu) = &app.menu else {
        ui.global::<OpenMenu>().set_kind(0);
        return;
    };
    ui.global::<OpenMenu>().set_side_rows(ModelRc::default());
    ui.global::<OpenMenu>().set_rows(rows(&menu.entries));
    ui.global::<OpenMenu>().set_at(menu.at as i32);
    ui.global::<OpenMenu>().set_kind(menu.kind as i32);
}

/// The numbers change while an answer is written.
pub fn keep_up_to_date(ui: &AppWindow, app: &Shared) {
    if app.borrow().menu.as_ref().is_none_or(|menu| menu.kind != Kind::Context) {
        return;
    }
    let mut new = Menu::new(Kind::Context, app);
    if let Some(old) = &app.borrow().menu {
        if old.entries == new.entries {
            return;
        }
        new.at = old.at;
    }
    show(ui, app, Some(new));
}

/// Returns false when the key means something else.
pub fn key(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, text: &SharedString, shift: bool) -> bool {
    let Some(kind) = app.borrow().menu.as_ref().map(|menu| menu.kind) else {
        return false;
    };
    if kind == Kind::Window {
        return window::key(ui, app, timers, text);
    }
    let is = |key: Key| *text == SharedString::from(key);
    if is(Key::Escape) {
        close(ui, app);
    } else if is(Key::DownArrow) || is(Key::UpArrow) {
        if let Some(menu) = &mut app.borrow_mut().menu {
            menu.step(if is(Key::DownArrow) { 1 } else { menu.entries.len() - 1 });
            ui.global::<OpenMenu>().set_at(menu.at as i32);
        }
    } else if (is(Key::Return) || is(Key::Tab)) && !shift {
        let at = app.borrow().menu.as_ref().map_or(0, |menu| menu.at);
        choose(ui, app, timers, at);
    } else {
        return false;
    }
    true
}

/// The mouse or the keys are at a line.
pub fn point(ui: &AppWindow, app: &Shared, at: usize) {
    if let Some(menu) = &mut app.borrow_mut().menu {
        menu.at = at;
        ui.global::<OpenMenu>().set_at(at as i32);
    }
}

pub fn choose(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, at: usize) {
    let chosen = app.borrow().menu.as_ref().and_then(|menu| Some((menu.kind, menu.entries.get(at)?.action?)));
    let Some((kind, action)) = chosen else {
        return;
    };
    if let Action::Group(group) = action {
        return window::open(ui, app, group, false);
    }
    close(ui, app);
    if kind == Kind::Commands {
        ui.invoke_put_text("".into());
    }
    ui.invoke_focus_input();
    actions::run(ui, app, timers, action);
}

/// The line on the model's button.
pub fn show_effort(ui: &AppWindow, app: &Shared) {
    let app = app.borrow();
    ui.set_effort(app.model.efforts().nearest(app.effort).label().into());
}

fn set_effort(ui: &AppWindow, app: &Shared, effort: Effort) {
    effort::set(app, effort);
    show_effort(ui, app);
}
