//! The end of a reply: what stands below it, and what comes next. A model that has used tools for
//! many rounds pauses, and goes on when the user says so.

use std::rc::Rc;

use crate::app::{Shared, Timers};
use crate::cloud::{self, Pending};
use crate::conversation::refresh;
use crate::notify::{self, Reason};
use crate::replying::{ask, begin};
use crate::tidy::Moment;
use crate::{clock, editing, page_check, results, status, waiting, AppWindow};

/// How a reply ended.
pub enum End {
    Done,
    /// The model wants to go on, but has used tools for so long that the user should have a look.
    Paused,
    Stopped,
    Failed(String),
}

/// Let the model go on after a pause.
pub fn go_on(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    let paused = {
        let app = app.borrow();
        !app.busy && app.chats[app.current].messages.last().is_some_and(|message| message.paused)
    };
    if !paused || cloud::asks_first(ui, app, Pending::GoOn) {
        return;
    }
    editing::cancel(ui, app);
    {
        let app = &mut *app.borrow_mut();
        app.make_room_between_tools();
        if let Some(message) = app.chats[app.current].messages.last_mut() {
            message.paused = false;
            message.note.clear();
        }
    }
    begin(ui, app, timers);
}

pub fn stop_reply(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    finish(ui, app, timers, End::Stopped);
}

pub fn finish(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, end: End) {
    // The answer goes on when its page has to be looked at first.
    if matches!(end, End::Done) && page_check::start(ui, app) {
        return;
    }
    let done = matches!(end, End::Done | End::Paused);
    let whole = matches!(end, End::Done);
    let reason = match end {
        End::Done => Some(Reason::Done),
        End::Paused => Some(Reason::Paused),
        End::Failed(_) => Some(Reason::Failed),
        End::Stopped => None,
    };
    {
        let app = &mut *app.borrow_mut();
        if !app.busy {
            return;
        }
        app.stop_tools();
        app.stop_page_check();
        app.busy = false;
        app.model.stop();
        timers.stream.stop();
        let mut by = app.place().signature(app.model.name());
        if app.model.disobeyed() {
            by += " · it thought although thinking is off";
        }
        let mut numbers = format!("{}{}{by}", app.model.speed(), app.stats.prefill());
        if let Some(unseen) = app.unseen() {
            numbers = format!("{unseen} · {numbers}");
        }
        let messages = &mut app.chats[app.current].messages;
        if let Some(message) = messages.last_mut().filter(|message| !message.from_user) {
            message.draft = None;
            app.thinking.stop(message);
            message.time = Some(clock::now());
            message.paused = matches!(end, End::Paused);
            message.note = match end {
                End::Done if app.stats.cut => format!("Cut off at the token limit · {numbers}"),
                End::Done => format!("Done · {numbers}"),
                End::Stopped => format!("Stopped · {numbers}"),
                End::Paused => format!("Paused after {} rounds of tools · {numbers}", app.tooling.rounds),
                End::Failed(problem) => format!("The model could not answer: {problem}"),
            };
        }
        if done {
            app.make_room(Moment::AfterAnswer);
        }
        app.transcript.update(&app.chats[app.current].messages, false);
        app.save_chat();
    }
    ui.set_busy(false);
    status::refresh(ui, app);
    refresh(ui, app);
    let opened = if whole { results::finished(ui, app) } else { None };
    if !done {
        waiting::give_back(ui, app);
    } else if let Some(next) = waiting::take(ui, app) {
        ask(ui, app, timers, &next.text, next.items);
        return;
    } else {
        app.borrow_mut().read_ahead();
    }
    if let Some(reason) = opened.or(reason) {
        notify::tell(ui, app, reason);
    }
}
