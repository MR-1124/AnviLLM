//! Changing a question that was sent. It goes back into the message box, and sending it replaces
//! the old one and everything after it. Until then nothing changes.

use slint::ComponentHandle;

use crate::app::Shared;
use crate::attaching::{self, Item};
use crate::pictures::{self, Source};
use crate::{exchange, status, AppWindow, MessageBar};

pub struct Editing {
    /// Id of the chat, because the user may open another one.
    chat: String,
    message: usize,
    draft: Draft,
}

/// What was in the message box before.
pub struct Draft {
    text: String,
    items: Vec<Item>,
}

impl Draft {
    pub fn put_back(self, ui: &AppWindow, app: &Shared) {
        app.borrow_mut().attached.put_back(self.items);
        ui.invoke_put_text(self.text.into());
        attaching::show(ui, app);
    }
}

pub fn start(ui: &AppWindow, app: &Shared, message: usize) {
    cancel(ui, app);
    let (text, note) = {
        let app = &mut *app.borrow_mut();
        let folder = app.picture_folder();
        let chat = &app.chats[app.current];
        let Some(question) = chat.messages.get(message).filter(|message| message.from_user) else {
            return;
        };
        let mut items = Vec::new();
        for picture in &question.pictures {
            match pictures::prepare(Source::File(folder.join(&picture.name))) {
                Ok(picture) => items.push(Item::Picture(picture)),
                Err(_) => app.notice = Some("An image from this message is missing".to_owned()),
            }
        }
        // The notes are searched again when it is sent.
        items.extend(question.files.iter().filter(|file| !file.notes).cloned().map(Item::File));
        let later = &chat.messages[message + 1..];
        let note = match (later.is_empty(), exchange::changed_files(later)) {
            (true, _) => "Editing a message",
            (false, false) => "Sending replaces this message and everything after it",
            (false, true) => "Sending replaces everything from here. Changed files stay changed",
        };
        let draft = Draft { text: ui.invoke_input_text().into(), items: app.attached.take() };
        app.attached.put_back(items);
        app.editing = Some(Editing { chat: chat.id.clone(), message, draft });
        (question.text.clone(), note)
    };
    ui.global::<MessageBar>().set_editing(note.into());
    ui.invoke_put_text(text.into());
    attaching::show(ui, app);
    status::refresh(ui, app);
    ui.invoke_focus_input();
}

fn end(ui: &AppWindow, app: &Shared) -> Option<Editing> {
    let editing = app.borrow_mut().editing.take()?;
    ui.global::<MessageBar>().set_editing("".into());
    Some(editing)
}

/// Leave the chat as it is. Returns false when nothing was being edited.
pub fn cancel(ui: &AppWindow, app: &Shared) -> bool {
    let Some(editing) = end(ui, app) else {
        return false;
    };
    app.borrow_mut().attached.take();
    editing.draft.put_back(ui, app);
    true
}

/// Another chat is on screen now.
pub fn cancel_elsewhere(ui: &AppWindow, app: &Shared) {
    let elsewhere = {
        let app = app.borrow();
        app.editing.as_ref().is_some_and(|editing| editing.chat != app.chats[app.current].id)
    };
    if elsewhere {
        cancel(ui, app);
    }
}

/// The new question is about to be sent, so the old one and what follows goes. The draft can go
/// back into the box afterwards.
pub fn replace(ui: &AppWindow, app: &Shared) -> Option<Draft> {
    let editing = end(ui, app)?;
    let app = &mut *app.borrow_mut();
    let count = app.chats[app.current].messages.len();
    if app.chats[app.current].id == editing.chat && editing.message < count {
        app.forget(editing.message..count);
    }
    Some(editing.draft)
}
