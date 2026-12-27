//! Shows a chat, and handles scrolling and text selection.

use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::{Model, VecModel};

use crate::app::{Chat, Shared, Timers};
use crate::projects::show_folder;
use crate::finishing::stop_reply;
use crate::scrolling::Scroll;
use crate::side_panel::refresh_sidebar;
use crate::tooling::show_mode;
use crate::transcript::{holds_files, Click, Place};
use crate::{forge, context, editing, menus, message_bar, pulse, AppWindow};

const DOUBLE_CLICK: Duration = Duration::from_millis(450);

pub fn show_chat(ui: &AppWindow, app: &Shared, index: usize) {
    {
        let app = &mut *app.borrow_mut();
        let index = index.min(app.chats.len() - 1);
        if app.current != index {
            app.current = index;
            app.model.stop_ahead();
            // What was allowed in one chat says nothing about another.
            app.tooling.approvals.forget();
        }
        app.confirm_delete = None;
        app.load_chat(index);
        app.tooling.approvals.untrusted = holds_files(&app.chats[app.current].messages);
        app.transcript.start_over();
        app.transcript.update(&app.chats[app.current].messages, false);
        app.scroll = Scroll::default();
        app.sidebar.rebuild(&app.projects, &app.chats);
        ui.set_chat_title(app.chats[app.current].title.as_str().into());
        ui.set_copied_block(-1);
        context::show(ui, app);
    }
    menus::leave_chat(ui, app);
    editing::cancel_elsewhere(ui, app);
    show_folder(ui, app);
    show_mode(ui, app);
    refresh_sidebar(ui, app);
    refresh(ui, app);
}

pub fn new_chat(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, project: Option<usize>) {
    stop_reply(ui, app, timers);
    {
        let app = &mut *app.borrow_mut();
        // Reuse a chat that was started but never written in.
        if app.chats[0].is_new() {
            app.chats[0].project = project;
            // It may have been emptied after something was allowed in it, for another project.
            app.tooling.approvals.forget();
        } else {
            app.chats.insert(0, Chat::new(project));
            app.current += 1;
        }
        if let Some(project) = project {
            app.projects[project].open = true;
        }
    }
    show_chat(ui, app, 0);
    ui.invoke_focus_input();
}

/// The first press asks, the second one deletes.
pub fn delete_chat(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, index: usize) {
    if app.borrow().confirm_delete != Some(index) {
        app.borrow_mut().confirm_delete = Some(index);
        refresh_sidebar(ui, app);
        return;
    }
    let current = app.borrow().current;
    if index == current {
        stop_reply(ui, app, timers);
    }
    {
        let app = &mut *app.borrow_mut();
        app.confirm_delete = None;
        app.delete_chat(index);
        app.sidebar.rebuild(&app.projects, &app.chats);
    }
    if index == current {
        app.borrow_mut().model.stop_ahead();
        app.borrow_mut().tooling.approvals.forget();
        show_chat(ui, app, index);
        return;
    }
    if index < current {
        app.borrow_mut().current -= 1;
    }
    refresh_sidebar(ui, app);
}

pub fn toggle_thinking(ui: &AppWindow, app: &Shared) {
    {
        let app = &mut *app.borrow_mut();
        app.transcript.toggle_all_thoughts();
        app.transcript.update(&app.chats[app.current].messages, app.busy);
    }
    refresh(ui, app);
}

/// The thoughts of one answer.
pub fn toggle_thoughts(ui: &AppWindow, app: &Shared, message: usize) {
    {
        let app = &mut *app.borrow_mut();
        app.transcript.toggle_thoughts(message);
        app.transcript.update(&app.chats[app.current].messages, app.busy);
        app.scroll.stay();
    }
    refresh(ui, app);
}

pub fn fold(ui: &AppWindow, app: &Shared, place: Place) {
    {
        let app = &mut *app.borrow_mut();
        app.transcript.fold(place);
        app.transcript.update(&app.chats[app.current].messages, app.busy);
        app.scroll.stay();
    }
    refresh(ui, app);
}

/// Send the visible part of the conversation to Slint, changing only the rows that differ.
pub fn refresh(ui: &AppWindow, app: &Shared) {
    let app = &mut *app.borrow_mut();
    let view_height = ui.get_chat_height();
    app.scroll.settle(app.transcript.height(), view_height);
    let visible = app.transcript.visible(app.scroll.at, view_height);
    sync(&app.panels, visible.panels);
    sync(&app.runs, visible.runs);
    sync(&app.chips, visible.chips);
    sync(&app.shapes, visible.shapes);
    sync(&app.thumbs, visible.thumbs);
    pulse::show(ui, app, visible.pulse);
    message_bar::follow(ui, app);
    ui.set_content_height(app.transcript.height());
    ui.set_scroll(app.scroll.at);
    ui.set_empty(app.chats[app.current].messages.is_empty());
    forge::update(ui, app);
}

pub fn sync<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    let count = rows.len();
    for (index, row) in rows.into_iter().enumerate() {
        match model.row_data(index) {
            Some(current) if current == row => {}
            Some(_) => model.set_row_data(index, row),
            None => model.push(row),
        }
    }
    while model.row_count() > count {
        model.remove(model.row_count() - 1);
    }
}

pub fn scroll_to(ui: &AppWindow, app: &Shared, to: Option<f32>, delta: f32) {
    {
        let app = &mut *app.borrow_mut();
        let to = to.unwrap_or(app.scroll.at) + delta;
        app.scroll.move_to(to, app.transcript.height(), ui.get_chat_height());
    }
    refresh(ui, app);
}

pub fn press(ui: &AppWindow, app: &Shared, x: f32, y: f32) {
    {
        let app = &mut *app.borrow_mut();
        let now = Instant::now();
        let count = match app.last_press {
            Some((at, px, py, count))
                if now - at < DOUBLE_CLICK && (px - x).abs() < 4.0 && (py - y).abs() < 4.0 =>
            {
                count % 3 + 1
            }
            _ => 1,
        };
        app.last_press = Some((now, x, y, count));
        app.pointer = (x, y);
        app.dragging = count == 1;
        let click = match count {
            1 => Click::Single,
            2 => Click::Word,
            _ => Click::Block,
        };
        app.transcript.press(x, y + app.scroll.at, click);
    }
    refresh(ui, app);
    ui.invoke_clear_input_selection();
    ui.invoke_focus_input();
}

pub fn drag_selection(ui: &AppWindow, app: &Shared) {
    let (x, y) = app.borrow().pointer;
    let height = ui.get_chat_height();
    let outside = if y < 0.0 { y } else { (y - height).max(0.0) };
    if outside != 0.0 {
        let step = (outside * 0.4).clamp(-40.0, 40.0);
        scroll_to(ui, app, None, step);
    }
    {
        let app = &mut *app.borrow_mut();
        let y = y.clamp(0.0, height) + app.scroll.at;
        app.transcript.drag(x, y);
    }
    refresh(ui, app);
}
