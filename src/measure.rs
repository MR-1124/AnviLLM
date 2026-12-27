//! `--state NAME` brings the window to a fixed state, so its cost can be measured unattended.

use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, TimerMode};

use crate::app::{Shared, Timers};
use crate::brain_panel::toggle_brain;
use crate::conversation::show_chat;
use crate::replying::start_reply;
use crate::script::THINK_LONG;
use crate::AppWindow;

/// How often the example chat is repeated to make a long one.
const LONG_CHAT_COPIES: usize = 400;
const QUESTION: &str = "How do experts work?";

/// States: `idle`, `replying`, `thinking`, `brain`, `brain-replying`,
/// `brain-replying-plain` (without the neuron paths), `long-chat`, `start` and `start-plain`, the
/// start screen with and without the forge.
pub fn enter(state: &str, ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    match state {
        "replying" => keep_replying(ui, app, timers, QUESTION),
        "thinking" => keep_replying(ui, app, timers, THINK_LONG),
        "brain" => toggle_brain(ui, app, timers),
        "brain-replying" => {
            toggle_brain(ui, app, timers);
            keep_replying(ui, app, timers, QUESTION);
        }
        "brain-replying-plain" => {
            app.borrow_mut().brain.show_paths(false);
            toggle_brain(ui, app, timers);
            keep_replying(ui, app, timers, QUESTION);
        }
        "start" | "start-plain" => {
            let app = &mut *app.borrow_mut();
            app.forge.on = state == "start";
            app.chats[0].messages.clear();
        }
        "long-chat" => {
            let messages = &mut app.borrow_mut().chats[0].messages;
            let once = messages.clone();
            messages.extend(std::iter::repeat_n(once, LONG_CHAT_COPIES).flatten());
        }
        _ => {}
    }
    show_chat(ui, app, 0);
}

/// Start the same reply again, in an emptied chat, whenever one ends.
fn keep_replying(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, question: &'static str) {
    let (weak, app, again) = (ui.as_weak(), app.clone(), Rc::downgrade(timers));
    timers.measure.start(TimerMode::Repeated, Duration::from_millis(500), move || {
        if app.borrow().busy {
            return;
        }
        app.borrow_mut().chats[0].messages.clear();
        if let Some(timers) = again.upgrade() {
            show_chat(&weak.unwrap(), &app, 0);
            start_reply(&weak.unwrap(), &app, &timers, question);
        }
    });
}
