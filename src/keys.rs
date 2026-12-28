//! The keyboard shortcuts. They are asked before the text fields get a key.

use std::rc::Rc;

use slint::platform::Key;
use slint::{ComponentHandle, SharedString};

use crate::app::{Shared, Timers};
use crate::brain_panel::toggle_brain;
use crate::conversation::{new_chat, refresh, scroll_to, toggle_thinking};
use crate::finishing::stop_reply;
use crate::tools::Answer;
use crate::{
    about, attaching, cloud, editing, menus, pasting, project_settings, renaming, search, settings, tooling, About, AppWindow, CloudSettings, MessageBar,
    McpForm, SettingsPage, Side, Viewer,
};

type KeyEvent = slint::private_unstable_api::re_exports::KeyEvent;

/// Returns false when the key means something else, such as a letter.
pub fn pressed(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, event: &KeyEvent) -> bool {
    let viewer = ui.global::<Viewer>();
    if viewer.get_shown() {
        // What lies below can't be seen, so no key changes it.
        if event.text == SharedString::from(Key::Escape) {
            viewer.invoke_close();
        }
        return true;
    }
    if ui.global::<About>().get_shown() {
        // Nothing here takes keys, and none may change what lies below.
        if event.text == SharedString::from(Key::Escape) {
            about::close(ui);
        }
        return true;
    }
    if app.borrow().settings.is_some() {
        // Its fields get every other key.
        if event.text == SharedString::from(Key::Escape) {
            project_settings::close(ui, app);
            return true;
        }
        if event.modifiers.control && event.text == SharedString::from(Key::Return) {
            project_settings::save(ui, app);
            return true;
        }
        return false;
    }
    if ui.global::<CloudSettings>().get_shown() {
        if event.text == SharedString::from(Key::Escape) {
            cloud::settings::close(ui, app);
            return true;
        }
        return false;
    }
    if ui.global::<McpForm>().get_shown() {
        if event.text == SharedString::from(Key::Escape) {
            settings::close_mcp_form(ui);
            return true;
        }
        return false;
    }
    if ui.global::<SettingsPage>().get_shown() {
        if event.text == SharedString::from(Key::Escape) {
            settings::close(ui, app);
            return true;
        }
        return false;
    }
    let bar = ui.global::<MessageBar>();
    if bar.get_more_open() && event.text == SharedString::from(Key::Escape) {
        bar.set_more_open(false);
        return true;
    }
    if app.borrow().renaming.is_some() {
        // The text field in the sidebar gets every other key.
        return event.text == SharedString::from(Key::Escape) && renaming::cancel(ui, app);
    }
    if menus::key(ui, app, timers, &event.text, event.modifiers.shift) {
        return true;
    }
    let is = |key: Key| event.text == SharedString::from(key);
    if ui.get_searching() && (is(Key::Escape) || is(Key::Return)) {
        let found = app.borrow().sidebar.first_chat().filter(|_| is(Key::Return));
        search::clear(ui, app);
        if let Some(chat) = found {
            ui.global::<Side>().invoke_open_chat(chat as i32);
        }
        return true;
    }
    if is(Key::Backtab) || (event.modifiers.shift && is(Key::Tab)) {
        tooling::next_mode(ui, app);
        return true;
    }
    if is(Key::F2) {
        let current = app.borrow().current;
        renaming::start(ui, app, current);
        return true;
    }
    if event.modifiers.control && is(Key::Return) {
        return match event.modifiers.shift {
            true => tooling::allow_for_chat(ui, app, timers),
            false => tooling::answer(ui, app, timers, Answer::Allow),
        };
    }
    if is(Key::Escape) && tooling::answer(ui, app, timers, Answer::Deny) {
        return true;
    }
    if event.modifiers.control && !event.modifiers.alt {
        match event.text.to_lowercase().as_str() {
            "b" => toggle_brain(ui, app, timers),
            "n" => new_chat(ui, app, timers, None),
            "," => settings::open(ui, app),
            "k" => ui.invoke_start_search(),
            "t" => toggle_thinking(ui, app),
            "u" => attaching::choose(ui, app),
            "v" => return attaching::paste(ui, app, false) || (!ui.get_searching() && pasting::paste(ui, app)),
            // What was selected last counts: a press in the chat takes the selection of the box away.
            "c" if !ui.invoke_input_has_selection() && app.borrow().transcript.has_selection() => {
                let text = app.borrow().transcript.selected_text();
                ui.invoke_copy_text(text.into());
            }
            "a" if ui.invoke_input_is_empty() => {
                app.borrow_mut().transcript.select_all();
                refresh(ui, app);
            }
            _ => return false,
        }
        return true;
    }
    if event.modifiers.alt && event.text.eq_ignore_ascii_case("v") {
        return attaching::paste(ui, app, true);
    }
    if is(Key::Escape) {
        if app.borrow().busy {
            stop_reply(ui, app, timers);
        } else if editing::cancel(ui, app) {
            // The message stays as it was.
        } else if app.borrow_mut().transcript.clear_selection() {
            refresh(ui, app);
        } else if app.borrow().brain.visible() {
            toggle_brain(ui, app, timers);
        }
        return true;
    }
    let arrow = if is(Key::DownArrow) { 1 } else if is(Key::UpArrow) { -1 } else { 0 };
    if arrow != 0 && app.borrow().brain.visible() && ui.invoke_input_is_empty() {
        app.borrow_mut().brain.inspect_step(arrow);
        return true;
    }
    let page = ui.get_chat_height() - 60.0;
    if is(Key::PageDown) || is(Key::PageUp) {
        scroll_to(ui, app, None, if is(Key::PageDown) { page } else { -page });
        return true;
    }
    false
}
