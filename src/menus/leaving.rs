//! An open menu belongs to the chats as they were when it opened: "Rename" and "Delete" know their
//! chat by its place in the list, and the cloud question knows its message by its number. When
//! another chat comes on screen, both mean something else, so the menu and the question go.

use slint::ComponentHandle;

use crate::app::{App, Shared};
use crate::{AppWindow, OpenMenu};

/// Another chat comes on screen, by a key, a click or a message that was waiting.
pub fn leave_chat(ui: &AppWindow, app: &Shared) {
    app.borrow_mut().forget_menu();
    ui.global::<OpenMenu>().set_kind(0);
}

impl App {
    fn forget_menu(&mut self) {
        self.menu = None;
        self.cloud.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use crate::app::{build, Chat, Contents};
    use crate::cloud::Pending;
    use crate::menus::{actions::Action, entry, Kind, Menu};

    fn open(kind: Kind, action: Action) -> Option<Menu> {
        Some(Menu { kind, at: 0, entries: vec![entry("", "", action)], side: None })
    }

    #[test]
    fn a_new_chat_drops_the_cloud_question() {
        let app = build(Default::default(), Contents::Examples { extra_chats: 0 });
        let app = &mut *app.borrow_mut();
        let last = app.chats[0].messages.len() - 1;
        app.menu = open(Kind::Cloud, Action::SendInNewChat);
        app.cloud.pending = Some(Pending::Again(last));
        app.chats.insert(0, Chat::new(None));
        // Enter would look for this message in the empty chat, and that ended the program.
        assert!(app.chats[0].messages.get(last).is_none());
        app.forget_menu();
        assert!(app.menu.is_none() && app.cloud.pending.is_none());
    }

    #[test]
    fn a_new_chat_closes_the_menu_of_another() {
        let app = build(Default::default(), Contents::Examples { extra_chats: 0 });
        let app = &mut *app.borrow_mut();
        let title = app.chats[1].title.clone();
        app.menu = open(Kind::Row, Action::DeleteChat(1));
        app.chats.insert(0, Chat::new(None));
        // The menu was opened for this chat, and would now delete the one before it.
        assert!(app.chats[2].title == title && app.chats[1].title != title);
        app.forget_menu();
        assert!(app.menu.is_none());
    }
}
