//! Giving a chat another name, in its line in the sidebar.

use slint::ComponentHandle;

use crate::app::{App, Chat, Shared, NEW_CHAT};
use crate::side_panel::refresh_sidebar;
use crate::transcript::Message;
use crate::{AppWindow, SideMenu};

const LONGEST: usize = 100;
const LONGEST_AUTOMATIC: usize = 60;

/// The line of this chat becomes a text field.
pub fn start(ui: &AppWindow, app: &Shared, chat: usize) {
    {
        let app = &mut *app.borrow_mut();
        app.confirm_delete = None;
        app.renaming = app.chats.get(chat).map(|chat| chat.id.clone());
    }
    ui.set_sidebar_open(true);
    refresh_sidebar(ui, app);
}

/// Returns false when no chat was being renamed.
pub fn cancel(ui: &AppWindow, app: &Shared) -> bool {
    let was = app.borrow_mut().renaming.take().is_some();
    if was {
        refresh_sidebar(ui, app);
        ui.invoke_focus_input();
    }
    was
}

pub fn connect(ui: &AppWindow, app: &Shared) {
    let rows = ui.global::<SideMenu>();
    let (weak, renamed) = (ui.as_weak(), app.clone());
    rows.on_rename(move |name| {
        let ui = weak.unwrap();
        renamed.borrow_mut().rename(name.as_str());
        if cancel(&ui, &renamed) {
            let app = renamed.borrow();
            ui.set_chat_title(app.chats[app.current].title.as_str().into());
        }
    });
    let (weak, app) = (ui.as_weak(), app.clone());
    rows.on_start_rename(move |chat| start(&weak.unwrap(), &app, chat as usize));
}

impl App {
    /// An empty name changes nothing.
    fn rename(&mut self, name: &str) {
        let name: String = name.trim().chars().take(LONGEST).collect();
        let Some(index) = self.chats.iter().position(|chat| Some(&chat.id) == self.renaming.as_ref()) else {
            return;
        };
        if name.is_empty() || name == self.chats[index].title {
            return;
        }
        self.chats[index].title = name;
        self.save_list();
        if index == self.current {
            self.save_chat();
        }
    }

    /// The first question names a chat, unless the user has already done that.
    pub fn name_after(&mut self, question: &Message) {
        let chat = &mut self.chats[self.current];
        if chat.messages.is_empty() && chat.title == NEW_CHAT {
            chat.title = name_of(question);
        }
    }
}

impl Chat {
    /// Its name comes from its first question, so another question gives it another name.
    pub fn named_by_itself(&self) -> bool {
        self.messages.first().is_some_and(|question| self.title == name_of(question))
    }
}

fn name_of(question: &Message) -> String {
    let file = question.files.first().map_or("Picture", |file| match file.pasted {
        true => file.text.trim_start().lines().next().unwrap_or_default(),
        false => &file.name,
    });
    question.text.lines().next().unwrap_or(file).chars().take(LONGEST_AUTOMATIC).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{build, Contents};

    #[test]
    fn a_chosen_name_is_never_replaced() {
        let app = build(Default::default(), Contents::Examples { extra_chats: 0 });
        let app = &mut *app.borrow_mut();
        app.chats = vec![Chat::new(None), Chat::new(None)];
        app.renaming = Some(app.chats[0].id.clone());
        app.rename("  Hex game  ");
        let question = Message::user("What is a hexagon?");
        app.name_after(&question);
        assert_eq!(app.chats[0].title, "Hex game");
        app.rename("   ");
        assert_eq!(app.chats[0].title, "Hex game");
        app.current = 1;
        app.name_after(&question);
        assert_eq!(app.chats[1].title, "What is a hexagon?");
        // The first question is changed.
        app.chats[1].messages.push(question);
        app.forget(0..1);
        app.name_after(&Message::user("What is an octagon?"));
        assert_eq!(app.chats[1].title, "What is an octagon?");
        app.chats[1].messages.push(Message::user("What is an octagon?"));
        app.chats[1].title = "Shapes".to_owned();
        app.forget(0..1);
        assert_eq!(app.chats[1].title, "Shapes");
        app.model.close();
    }
}
