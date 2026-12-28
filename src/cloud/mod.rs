//! Models that run at a service on the internet, for those who have a key for one, or in another
//! engine on this computer. The first start begins with AnviLLM's own model, and later ones with the
//! model of the last time. Nothing here touches the network before a message is sent to such a model,
//! or the user asks a service what it has.

pub mod address;
mod body;
mod calls;
pub mod http;
mod json;
pub mod key;
mod limits;
mod model;
mod models;
mod picking;
pub mod place;
mod problem;
mod remember;
mod seen;
mod service;
pub mod settings;
mod stream;
#[cfg(test)]
mod tests;

use std::rc::Rc;

pub use key::forget_all as forget_all_keys;
pub use remember::{at_start, Chosen};
pub use service::Service;

use crate::app::{Shared, Timers};
use crate::brain::BrainState;
use crate::brain_panel::toggle_brain;
use crate::conversation::new_chat;
use crate::finishing::go_on;
use crate::replying::{answer_again, start_reply};
use crate::tooling::Tooling;
use crate::transcript::Message;
use crate::engine::{self, Model};
use crate::{attaching, menus, status, AppWindow};
use model::CloudModel;

#[derive(Default)]
pub struct Cloud {
    pub services: Vec<Service>,
    /// The one in use, or `None` for the model on this computer.
    pub active: Option<usize>,
    /// What waits for the user's answer.
    pub pending: Option<Pending>,
    /// The form that is on screen.
    form: Option<picking::Form>,
}

impl Cloud {
    pub fn starting_with(active: Option<usize>) -> Self {
        Self { active, ..Self::default() }
    }
}

/// Something the user wants to send.
#[derive(Clone)]
pub enum Pending {
    Send(String),
    /// Another answer to a question.
    Again(usize),
    /// More work on the last question, after a pause.
    GoOn,
}

/// It gets its key itself, on its own thread, because a keyring may have to be unlocked first.
fn connect(service: Service) -> Box<dyn Model> {
    Box::new(CloudModel::new(service, None))
}

/// Change to a cloud model, or back to the one on this computer.
pub fn use_model(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, which: Option<usize>) {
    // The one on this computer can be chosen and still not be loaded.
    let unloaded = which.is_none() && app.borrow().model.is_unloaded();
    if app.borrow().cloud.active != which || unloaded {
        change(ui, app, timers, which);
    }
}

/// Load the model on this computer once more, with the settings as they are now.
pub fn load_again(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    change(ui, app, timers, None);
}

/// Go on with the model that was in use, after something else had its place.
pub fn come_back(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    let which = app.borrow().cloud.active;
    change(ui, app, timers, which);
}

fn change(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, which: Option<usize>) {
    if app.borrow().busy {
        menus::say(ui, app, "Wait for the answer or stop it before you change the model");
        return;
    }
    let service = which.and_then(|at| app.borrow().cloud.services.get(at).cloned());
    if app.borrow().brain.visible() {
        toggle_brain(ui, app, timers);
    }
    let notice = {
        let app = &mut *app.borrow_mut();
        app.cloud.active = which.filter(|_| service.is_some());
        let notice = match service {
            Some(service) => {
                let notice = place::change_notice(&service);
                app.model.replace(connect(service));
                Some(notice)
            }
            None => {
                app.model.replace(engine::chosen());
                app.note_options();
                None
            }
        };
        app.brain = BrainState::new(app.model.experts());
        // Real models never get simulated tools. What was allowed was allowed for the other model.
        let mode = app.tooling.approvals.mode;
        let untrusted = app.tooling.approvals.untrusted;
        app.tooling = Tooling::new(app.model.simulated());
        app.tooling.approvals.mode = mode;
        app.tooling.approvals.untrusted = untrusted;
        app.loading = Default::default();
        app.save_list();
        notice
    };
    app.borrow_mut().notice = notice;
    status::refresh(ui, app);
}

/// Whether the user has to say yes before this goes to a service, because the chat has something
/// in it that the service has not seen. Nothing is lost: what was typed goes back into its box.
pub fn asks_first(ui: &AppWindow, app: &Shared, pending: Pending) -> bool {
    let Some(host) = app.borrow().unseen_by() else {
        return false;
    };
    if let Pending::Send(text) = &pending {
        ui.invoke_put_text(text.as_str().into());
    }
    app.borrow_mut().cloud.pending = Some(pending);
    menus::ask_before_sending(ui, app, &host);
    true
}

/// The user lets the whole chat go to the service.
pub fn send_all(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    let pending = {
        let app = &mut *app.borrow_mut();
        app.share();
        app.cloud.pending.take()
    };
    match pending {
        Some(Pending::Send(text)) => {
            ui.invoke_put_text("".into());
            start_reply(ui, app, timers, &text);
        }
        Some(Pending::Again(message)) => answer_again(ui, app, timers, message),
        Some(Pending::GoOn) => go_on(ui, app, timers),
        None => {}
    }
}

fn question(messages: &[Message]) -> Option<String> {
    messages.iter().rev().find(|message| message.from_user).map(|message| message.text.clone())
}

/// Only the new message goes, in a chat of its own in the same project.
pub fn send_in_new_chat(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    let (pending, project) = {
        let app = &mut *app.borrow_mut();
        let pending = app.cloud.pending.take();
        let chat = &app.chats[app.current];
        let pending = pending.and_then(|pending| match pending {
            Pending::Send(text) => Some(text),
            Pending::GoOn => question(&chat.messages),
            Pending::Again(at) => question(&chat.messages[..=at]),
        });
        (pending, chat.project)
    };
    let Some(text) = pending else {
        return;
    };
    // Editing ends when the chat changes, and that would put the old draft back.
    let items = app.borrow_mut().attached.take();
    new_chat(ui, app, timers, project);
    let left = app.borrow_mut().attached.take();
    app.borrow_mut().attached.put_back(items);
    attaching::show(ui, app);
    ui.invoke_put_text("".into());
    start_reply(ui, app, timers, &text);
    if !left.is_empty() {
        app.borrow_mut().attached.put_back(left);
        attaching::show(ui, app);
    }
}
