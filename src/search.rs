//! Search in the titles and texts of all chats, from the field in the sidebar.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use slint::ComponentHandle;

use crate::app::{App, Shared};
use crate::side_panel::refresh_sidebar;
use crate::AppWindow;

/// The texts of the saved chats. They are only in memory during a search.
#[derive(Default)]
pub struct Search {
    wanted: String,
    texts: Arc<Mutex<Texts>>,
}

#[derive(Default)]
enum Texts {
    #[default]
    Unread,
    Reading,
    /// Id and text in small letters.
    Read(Vec<(String, String)>),
}

pub fn typed(ui: &AppWindow, app: &Shared, text: &str) {
    app.borrow_mut().search.wanted = text.trim().to_lowercase();
    if text.trim().is_empty() {
        app.borrow_mut().search = Search::default();
    } else {
        read_texts(ui, app);
    }
    find(ui, app);
}

/// On a thread of its own, because there may be many chats.
fn read_texts(ui: &AppWindow, app: &Shared) {
    let app = app.borrow();
    let (Some(storage), texts) = (app.storage.clone(), app.search.texts.clone()) else {
        return;
    };
    match texts.lock() {
        Ok(mut texts) if matches!(*texts, Texts::Unread) => *texts = Texts::Reading,
        _ => return,
    }
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let read = storage.texts();
        if let Ok(mut texts) = texts.lock() {
            *texts = Texts::Read(read);
        }
        let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_search_ready());
    });
}

pub fn find(ui: &AppWindow, app: &Shared) {
    {
        let app = &mut *app.borrow_mut();
        app.sidebar.found = app.found();
        app.sidebar.scroll = 0.0;
        app.sidebar.rebuild(&app.projects, &app.chats);
    }
    refresh_sidebar(ui, app);
}

pub fn clear(ui: &AppWindow, app: &Shared) {
    ui.invoke_clear_search();
    typed(ui, app, "");
    ui.invoke_focus_input();
}

impl App {
    /// Ids of the chats that fit, or `None` without a search.
    fn found(&self) -> Option<Vec<String>> {
        let wanted = &self.search.wanted;
        if wanted.is_empty() {
            return None;
        }
        let texts = self.search.texts.lock().ok()?;
        let texts: HashMap<&str, &str> = match &*texts {
            Texts::Read(all) => all.iter().map(|(chat, text)| (chat.as_str(), text.as_str())).collect(),
            _ => HashMap::new(),
        };
        let fits = self.chats.iter().filter(|chat| {
            fits(wanted, &chat.title.to_lowercase(), texts.get(chat.id.as_str()).copied().unwrap_or_default())
        });
        Some(fits.map(|chat| chat.id.clone()).collect())
    }
}

/// Every word has to be somewhere in the chat.
fn fits(wanted: &str, title: &str, text: &str) -> bool {
    wanted.split_whitespace().all(|word| title.contains(word) || text.contains(word))
}

#[cfg(test)]
mod tests {
    use super::fits;

    #[test]
    fn every_word_has_to_be_in_the_chat() {
        assert!(fits("bug scroll", "scrolling", "we fixed the bug"));
        assert!(!fits("bug brain", "scrolling", "we fixed the bug"));
    }
}
