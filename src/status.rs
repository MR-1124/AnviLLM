//! The model's name, and the line below the message box with the memory this window uses.

use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, TimerMode};

use crate::app::{Shared, Timers};
use crate::engine::State;
use crate::transcript::is_asked;
use crate::{context, menus, pulse, memory, tune, unloading, AppWindow};

/// Every wake-up costs power, so a resting window looks at its memory less often.
const BUSY: Duration = Duration::from_secs(1);
const RESTING: Duration = Duration::from_secs(5);

pub fn keep_up_to_date(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    refresh(ui, app);
    let (weak, app, again) = (ui.as_weak(), app.clone(), Rc::downgrade(timers));
    timers.status.start(TimerMode::Repeated, BUSY, move || {
        refresh(&weak.unwrap(), &app);
        if let Some(timers) = again.upgrade() {
            tune::look(&weak.unwrap(), &app, &timers);
        }
        let working = matches!(app.borrow().model.state(), State::Loading(_) | State::Unloading);
        let resting = !app.borrow().busy && !working;
        let pause = if resting { RESTING } else { BUSY };
        if let Some(timers) = again.upgrade().filter(|timers| timers.status.interval() != pause) {
            timers.status.set_interval(pause);
        }
    });
}

/// The model is about to be loaded or unloaded, and the next look may be seconds away.
pub fn look_often(timers: &Timers) {
    timers.status.set_interval(BUSY);
}

pub fn refresh(ui: &AppWindow, app: &Shared) {
    pulse::tell(ui, &mut app.borrow_mut());
    menus::keep_up_to_date(ui, app);
    // A model that has just been loaded can have other levels.
    menus::show_effort(ui, app);
    let model = app.borrow().model.state();
    if let State::Loading(part) = model {
        let mut app = app.borrow_mut();
        let building = app.model.building();
        app.loading.note(part, building);
    }
    let app = app.borrow();
    context::show(ui, &app);
    unloading::show(ui, &app);
    // A real model shares this process, and most of its memory is not counted here. No number is
    // better than a wrong one.
    let memory = memory::private_bytes()
        .filter(|_| app.model.simulated())
        .map(|bytes| format!(" · this window uses {:.0} MB", bytes as f64 / 1_048_576.0))
        .unwrap_or_default();
    let name = app.model.name();
    ui.set_model_name(match &model {
        State::Ready(_) => name.into(),
        // Nothing is loaded for a cloud model.
        State::Loading(_) if app.model.cloud().is_some() => name.into(),
        State::Loading(_) if app.tune.running => "Auto tune is open".into(),
        State::Loading(_) => app.loading.about().into(),
        State::Failed(_) => format!("{name} is not running").into(),
        State::Unloading => "Unloading".into(),
        State::Unloaded => "Model unloaded".into(),
    });
    let asked = is_asked(&app.chats[app.current].messages);
    let state = match (app.busy, app.tooling.active, app.model.simulated()) {
        (true, true, _) if asked => "Waiting for your answer".to_owned(),
        (true, _, _) if app.page_check.running() => "Checking the page in a hidden browser".to_owned(),
        (true, true, true) => "Using simulated tools".to_owned(),
        (true, true, false) => "Using tools".to_owned(),
        (true, false, _) if matches!(model, State::Loading(_)) => app.loading.about_message(),
        (true, false, _) if app.model.looking() => {
            "Looking at the picture · this can take a while".to_owned()
        }
        (true, false, simulated) => match (app.read_percent(), simulated) {
            (Some(percent), _) => format!("Reading · {percent} %"),
            _ if app.model.reading().is_some() => "Reading".to_owned(),
            (None, true) => "Writing a simulated reply".to_owned(),
            (None, false) => "Writing".to_owned(),
        },
        _ if model == State::Unloading => "The model gives its memory back".to_owned(),
        _ if model == State::Unloaded => unloading::UNLOADED.to_owned(),
        (false, _, true) => "Prototype with simulated replies".to_owned(),
        (false, _, false) => "Runs on this computer only".to_owned(),
    };
    let loads_here = matches!(model, State::Loading(_)) && app.model.cloud().is_none() && !app.tune.running;
    let state = app.loading.explained().filter(|_| loads_here).unwrap_or(state);
    let place = app.place();
    let state = match app.busy {
        true => place.working(state, app.silence().filter(|_| app.writing())),
        false => place.idle(state),
    };
    ui.set_model_in_cloud(place.is_cloud());
    let failed = match &model {
        State::Failed(problem) => Some(problem),
        _ => None,
    };
    let problem = app.save_problem.as_ref().or(app.notice.as_ref()).or(failed);
    if let Some(problem) = problem {
        ui.set_status(problem.as_str().into());
        return;
    }
    let notes = if app.notes.on && app.model.cloud().is_none() { "Notes on · " } else { "" };
    ui.set_status(format!("{notes}{state}{memory}").into());
}
