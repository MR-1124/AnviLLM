//! Unload: the model on this computer gives its memory back while the window stays open, to read a
//! chat or to leave the graphics card to a game. The button beside the model's name and the line in
//! its menu do it, and both load it again. So does the next message.

use std::rc::Rc;

use slint::ComponentHandle;

use crate::app::{App, Shared, Timers};
use crate::brain::BrainState;
use crate::brain_panel::toggle_brain;
use crate::connecting::{on, Handles};
use crate::engine::State;
use crate::{cloud, menus, status, AppWindow, Unload, UnloadButton};

/// The line below the message box.
pub const UNLOADED: &str = "The model is unloaded and its memory is free. A new message loads it again";
const BUSY: &str = "Wait for the answer or stop it, then unload the model";
const BUILDING: &str = "The preparation for your graphics card can't be interrupted. Unload the model when it is loaded";

/// What the button would do now.
pub fn offered(app: &App) -> UnloadButton {
    if app.model.cloud().is_some() || app.tune.running {
        return UnloadButton::Hidden;
    }
    match app.model.state() {
        State::Ready(_) | State::Loading(_) => UnloadButton::Unload,
        State::Unloading | State::Unloaded => UnloadButton::Load,
        // Nothing is in the memory.
        State::Failed(_) => UnloadButton::Hidden,
    }
}

pub fn connect(to: &Handles) {
    on!(to.Unload.on_press, |ui, app, timers| press(&ui, &app, &timers));
}

pub fn show(ui: &AppWindow, app: &App) {
    ui.global::<Unload>().set_button(offered(app));
}

/// The button, or the line in the menu.
pub fn press(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    let offered = offered(&app.borrow());
    match offered {
        UnloadButton::Unload => unload(ui, app, timers),
        UnloadButton::Load => load(ui, app, timers),
        UnloadButton::Hidden => {}
    }
}

fn unload(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    let not_now = match &*app.borrow() {
        app if app.busy => Some(BUSY),
        app if app.model.building() => Some(BUILDING),
        _ => None,
    };
    if let Some(why) = not_now {
        return menus::say(ui, app, why);
    }
    if app.borrow().brain.visible() {
        toggle_brain(ui, app, timers);
    }
    {
        let app = &mut *app.borrow_mut();
        app.model.unload();
        app.brain = BrainState::new(app.model.experts());
        app.loading = Default::default();
        app.notice = None;
    }
    status::refresh(ui, app);
    status::look_often(timers);
}

fn load(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    cloud::load_again(ui, app, timers);
    status::look_often(timers);
}

/// Before a message goes to the model.
pub fn load_if_needed(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    if !app.borrow().model.is_unloaded() {
        return;
    }
    // It can say something about this very message.
    let notice = app.borrow_mut().notice.take();
    load(ui, app, timers);
    app.borrow_mut().notice = notice;
}
