//! The buttons of the message under the mouse: above a question, and on the last line of an answer.

use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};

use crate::app::{App, Shared, Timers};
use crate::conversation::{refresh, show_chat};
use crate::replying::answer_again;
use crate::transcript::{Message, Section};
use crate::{clock, editing, exchange, status, AppWindow, MessageBar};

/// Above a question the bar overlaps the first line a little, and stays below the top of the view
/// while a long one scrolls.
const ABOVE: f32 = 24.0;
const HEIGHT: f32 = 28.0;
const FROM_TOP: f32 = 4.0;
/// Letters of an answer that are quoted when nothing is selected.
const QUOTE: usize = 300;

#[derive(Default)]
pub struct Bar {
    /// Where the mouse is in the conversation.
    mouse: Option<f32>,
    section: Option<Section>,
}

pub fn connect(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    let bar = ui.global::<MessageBar>();
    let (weak, hovered) = (ui.as_weak(), app.clone());
    bar.on_hover(move |y| {
        hovered.borrow_mut().bar.mouse = (y >= 0.0).then_some(y);
        follow(&weak.unwrap(), &mut hovered.borrow_mut());
    });
    let (weak, of, copied) = (ui.as_weak(), app.clone(), Timer::default());
    bar.on_copy(move || {
        let ui = weak.unwrap();
        let Some(text) = with_section(&of, |app, section| text(app, section)) else {
            return;
        };
        ui.invoke_copy_text(text.into());
        ui.invoke_focus_input();
        ui.global::<MessageBar>().set_copied(true);
        let weak = weak.clone();
        copied.start(TimerMode::SingleShot, Duration::from_secs(2), move || {
            weak.unwrap().global::<MessageBar>().set_copied(false);
        });
    });
    let (weak, of) = (ui.as_weak(), app.clone());
    bar.on_reply(move || {
        let selected = of.borrow().transcript.selected_text();
        let words = with_section(&of, |app, section| match selected.is_empty() {
            true => first_part(&text(app, section)),
            false => selected,
        });
        let ui = weak.unwrap();
        let written = ui.invoke_input_text();
        let before = if written.is_empty() { String::new() } else { format!("{}\n\n", written.trim_end()) };
        ui.invoke_put_text(format!("{before}{}\n\n", quote(&words.unwrap_or_default())).into());
        ui.invoke_focus_input();
    });
    let (weak, of) = (ui.as_weak(), app.clone());
    bar.on_edit(move || {
        if let Some(message) = with_section(&of, |_, section| section.message) {
            editing::start(&weak.unwrap(), &of, message);
        }
    });
    let (weak, of) = (ui.as_weak(), app.clone());
    bar.on_cancel_edit(move || {
        editing::cancel(&weak.unwrap(), &of);
        weak.unwrap().invoke_focus_input();
    });
    let (weak, of, timers) = (ui.as_weak(), app.clone(), timers.clone());
    bar.on_try_again(move || {
        let ui = weak.unwrap();
        editing::cancel(&ui, &of);
        if let Some(message) = with_section(&of, |_, section| section.message) {
            answer_again(&ui, &of, &timers, message);
        }
        ui.invoke_focus_input();
    });
    let (weak, of) = (ui.as_weak(), app.clone());
    bar.on_delete(move || {
        let ui = weak.unwrap();
        editing::cancel(&ui, &of);
        if let Some(message) = with_section(&of, |_, section| section.message) {
            delete(&ui, &of, message);
        }
        ui.invoke_focus_input();
    });
}

fn with_section<T>(app: &Shared, use_it: impl FnOnce(&App, Section) -> T) -> Option<T> {
    let app = app.borrow();
    let section = app.bar.section?;
    (section.message < messages(&app).len()).then(|| use_it(&app, section))
}

fn messages(app: &App) -> &[Message] {
    &app.chats[app.current].messages
}

fn text(app: &App, section: Section) -> String {
    match section.question {
        true => messages(app)[section.message].text.clone(),
        false => exchange::answer(messages(app), section.message),
    }
}

/// Move the bar to the message under the mouse, or hide it.
pub fn follow(ui: &AppWindow, app: &mut App) {
    let bar = ui.global::<MessageBar>();
    // Its menu is open. Nothing scrolls until that is closed.
    if bar.get_more_open() {
        return;
    }
    let found = app.bar.mouse.and_then(|y| app.transcript.section_at(y + app.scroll.at));
    let count = messages(app).len();
    // The answer is still being written.
    let found = found.filter(|section| {
        section.message < count
            && (section.question || !app.busy || exchange::around(messages(app), section.message).end < count)
    });
    let changed = app.bar.section.map(|section| (section.message, section.question))
        != found.map(|section| (section.message, section.question));
    app.bar.section = found;
    let Some(section) = found else {
        bar.set_shown(false);
        return;
    };
    // An answer keeps its buttons at its end: above it they would look like the question's.
    let (x, y) = match section.question {
        true => (app.transcript.right(), place(section.top - app.scroll.at, section.bottom - app.scroll.at)),
        false => (section.end.0, (section.end.1 - app.scroll.at - HEIGHT * 0.5).round()),
    };
    bar.set_x(x);
    bar.set_y(y);
    if !changed && bar.get_shown() && bar.get_busy() == app.busy {
        return;
    }
    let messages = messages(app);
    let whole = exchange::around(messages, section.message);
    let time = match section.question {
        true => messages[section.message].time,
        false => messages[whole.clone()].iter().rev().find(|message| !message.from_user).and_then(|message| message.time),
    };
    // An answer can be tried again, and also a question that never got one.
    let last = whole.end == count && messages[whole.start].from_user;
    bar.set_time(time.map(clock::label).unwrap_or_default().into());
    bar.set_question(section.question);
    bar.set_latest(last && (!section.question || whole.len() == 1));
    bar.set_has_text(!text(app, section).is_empty());
    bar.set_changed_files(exchange::changed_files(&messages[whole]));
    bar.set_busy(app.busy);
    bar.set_copied(false);
    bar.set_shown(true);
}

fn place(top: f32, bottom: f32) -> f32 {
    let above = top - ABOVE;
    if above >= FROM_TOP { above } else { FROM_TOP.min((bottom - HEIGHT).max(above)) }
}

fn delete(ui: &AppWindow, app: &Shared, message: usize) {
    if app.borrow().busy {
        return;
    }
    let (current, empty) = {
        let app = &mut *app.borrow_mut();
        app.delete_exchange(message);
        app.transcript.update(&app.chats[app.current].messages, false);
        app.scroll.stay();
        (app.current, messages(app).is_empty())
    };
    if empty {
        show_chat(ui, app, current);
    }
    refresh(ui, app);
    status::refresh(ui, app);
}

/// The first paragraph, or less.
fn first_part(text: &str) -> String {
    let paragraph = text.trim().split("\n\n").next().unwrap_or_default();
    match paragraph.char_indices().nth(QUOTE) {
        Some((end, _)) => format!("{}…", paragraph[..end].trim_end()),
        None => paragraph.to_owned(),
    }
}

fn quote(text: &str) -> String {
    let lines = text.trim().lines().map(|line| format!("> {line}"));
    lines.collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_quotes_the_first_paragraph() {
        assert_eq!(quote(&first_part("One\ntwo\n\nThree")), "> One\n> two");
        assert_eq!(first_part(&"å".repeat(QUOTE + 5)).chars().count(), QUOTE + 1);
    }

    #[test]
    fn stays_in_view_while_its_message_does() {
        assert_eq!(place(100.0, 140.0), 76.0);
        assert_eq!(place(-500.0, 900.0), FROM_TOP, "a long answer");
        assert_eq!(place(-500.0, 20.0), 20.0 - HEIGHT, "its last line leaves");
        assert_eq!(place(10.0, 52.0), FROM_TOP);
    }
}
