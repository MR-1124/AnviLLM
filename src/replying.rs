//! Sends a message to the model and shows the answer as it arrives.

use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, TimerMode};

use crate::app::{App, Shared, Timers};
use crate::attaching::Item;
use crate::brain_panel::draw_brain;
use crate::context::Counted;
use crate::conversation::{refresh, show_chat};
use crate::engine::News;
use crate::cloud::{self, Pending};
use crate::finishing::{finish, End};
use crate::thinking::Stopwatch;
use crate::stats::Stats;
use crate::tooling;
use crate::tools::{self, Activity};
use crate::transcript::Message;
use crate::{attaching, clock, editing, exchange, page_check, status, unloading, AppWindow};

/// As often as the brain moves, so both can share a repaint.
const STREAM_FRAME: Duration = Duration::from_millis(50);

pub fn start_reply(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, text: &str) {
    if text.trim().is_empty() && app.borrow().attached.is_empty() {
        return;
    }
    if cloud::asks_first(ui, app, Pending::Send(text.to_owned())) {
        return;
    }
    let items = app.borrow_mut().attached.take();
    let draft = editing::replace(ui, app);
    ask(ui, app, timers, text, items);
    if let Some(draft) = draft {
        draft.put_back(ui, app);
    }
}

/// Answer a question once more. The first answer goes, whatever its tools have done stays.
pub fn answer_again(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, message: usize) {
    if cloud::asks_first(ui, app, Pending::Again(message)) {
        return;
    }
    {
        let app = &mut *app.borrow_mut();
        let messages = &app.chats[app.current].messages;
        let whole = exchange::around(messages, message);
        if app.busy || whole.end != messages.len() || !messages[whole.start].from_user {
            return;
        }
        let changed = exchange::changed_files(&messages[whole.clone()]);
        app.notice = changed.then(|| "Files that the first answer changed stay changed".to_owned());
        app.forget(whole.start + 1..whole.end);
    }
    begin(ui, app, timers);
}

pub fn ask(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, text: &str, items: Vec<Item>) {
    {
        let app = &mut *app.borrow_mut();
        if text.trim().is_empty() && items.is_empty() {
            return;
        }
        let question = app.question(text, items);
        app.notice = None;
        app.leave_out_foreign_thoughts();
        app.make_room_for_question(&question);
        app.name_after(&question);
        app.chats[app.current].messages.push(question);
    }
    begin(ui, app, timers);
}

/// The chat on screen ends with a question, or with tools after which the model paused. Give it to
/// the model.
pub fn begin(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    unloading::load_if_needed(ui, app, timers);
    {
        let app = &mut *app.borrow_mut();
        // The chat that was used last comes first.
        let chat = app.chats.remove(app.current);
        app.chats.insert(0, chat);
        app.current = 0;
        app.note_who_reads();
        app.leave_out_foreign_thoughts();
        app.tell_undone();
        app.note_programs();
        app.save_chat();
        let pictures = app.picture_folder();
        app.instructions = app.project_instructions().to_owned();
        let chat = app.chat_for_model();
        app.model.start(&chat, &pictures, app.effort);
        app.lend_documents();
        app.busy = true;
        app.thinking = Stopwatch::default();
        app.stats = Stats::start(&app.chats[0].id, app.model.state());
        match app.chats[0].messages.last().is_some_and(|message| message.from_user) {
            true => app.tooling.new_question(&app.chats[0].id),
            false => app.tooling.go_on(&app.chats[0].id),
        }
        app.notify.new_question();
        app.transcript.clear_selection();
    }
    attaching::show(ui, app);
    show_chat(ui, app, 0);
    {
        let app = &mut *app.borrow_mut();
        app.scroll.follow_end();
        app.transcript.update(&app.chats[app.current].messages, true);
    }
    refresh(ui, app);
    ui.set_busy(true);
    status::refresh(ui, app);
    keep_going(ui, app, timers);
}

impl App {
    /// The user's message, with what was added to it.
    fn question(&mut self, text: &str, items: Vec<Item>) -> Message {
        let mut question = Message { time: Some(clock::now()), ..Message::user(text) };
        for item in items {
            match item {
                Item::Picture(picture) => question.pictures.extend(self.keep_picture(&picture)),
                Item::File(file) => question.files.push(file),
            }
        }
        question.files.extend(self.look_in_notes(text));
        question
    }
}

/// Look for news from the model or its tools until the reply is done or a question comes up.
pub fn keep_going(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    let (weak, app, again) = (ui.as_weak(), app.clone(), Rc::downgrade(timers));
    timers.stream.start(TimerMode::Repeated, STREAM_FRAME, move || {
        let (Some(timers), ui) = (again.upgrade(), weak.unwrap()) else {
            return;
        };
        if app.borrow().page_check.running() {
            page_check::work(&ui, &app, &timers);
            return;
        }
        if !app.borrow().writing() {
            tooling::work(&ui, &app, &timers);
            return;
        }
        if app.borrow().brain.visible() {
            draw_brain(&ui, &app);
        }
        stream(&ui, &app, &timers);
    });
}

/// Add what the model has written since the last look.
fn stream(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    let mut end = None;
    let events = app.borrow_mut().model.poll();
    if events.is_empty() {
        {
            let state = &mut *app.borrow_mut();
            state.transcript.catch_up(&state.chats[state.current].messages);
        }
        refresh_if_stale(ui, app);
        return;
    }
    {
        let app = &mut *app.borrow_mut();
        let folder = app.folder();
        let chat = &mut app.chats[app.current];
        let messages = &mut chat.messages;
        if messages.last().is_none_or(|message| message.from_user || message.check.is_some() || !message.tools.is_empty()) {
            messages.push(Message { cloud: app.model.cloud().is_some(), ..Message::default() });
        }
        let message = messages.last_mut().expect("just added");
        let before = message.text.len() + message.thinking.len();
        let mut counted = None;
        for event in events {
            match event {
                News::Thinking(piece) => {
                    app.stats.word();
                    app.thinking.start();
                    message.thinking += &piece;
                }
                News::Text(piece) => {
                    app.stats.word();
                    app.thinking.stop(message);
                    message.source += &piece;
                }
                News::Done(usage) => {
                    app.thinking.stop(message);
                    app.stats.add(usage);
                    counted = Some(usage.context);
                    end = Some(End::Done);
                }
                News::Failed(problem) => end = Some(End::Failed(problem)),
            }
        }
        let done = matches!(end, Some(End::Done));
        let coming = app.model.coming();
        let reply = tools::parse(&message.source, done);
        message.text = reply.text;
        if message.text.len() + message.thinking.len() != before {
            app.transcript.wrote();
        }
        message.draft = reply.open.as_ref().and_then(|open| tools::describe(open, coming));
        if message.draft.is_some() {
            app.transcript.spin += 1;
        }
        let refused = match (&end, &reply.open, &folder) {
            (None, Some(open), Some(folder)) => app.tooling.refuse_early(&mut message.source, open, folder),
            _ => None,
        };
        if refused.is_some() {
            app.model.stop();
            message.draft = None;
        }
        if refused.is_some() || done && !reply.calls.is_empty() {
            message.tools = reply.calls.into_iter().map(Activity::new).chain(refused).collect();
            app.tooling.active = true;
            end = None;
        }
        if let Some(tokens) = counted {
            chat.context = Some(Counted::new(tokens, messages));
        }
        // The end of an answer and its tools are shown at once.
        match end.is_some() || app.tooling.active {
            true => app.transcript.update(messages, true),
            false => app.transcript.update_in_time(messages),
        }
    }
    refresh_if_stale(ui, app);
    if let Some(end) = end {
        finish(ui, app, timers, end);
    }
}

/// This looks many times a second, mostly without anything new to show.
fn refresh_if_stale(ui: &AppWindow, app: &Shared) {
    let stale = {
        let app = app.borrow();
        // The sign beside a tool that is being written turns with every look.
        let turns = app.chats[app.current].messages.last().is_some_and(|message| message.draft.is_some());
        turns || app.transcript.stale(app.pulse.is_some())
    };
    if stale {
        refresh(ui, app);
    }
}
