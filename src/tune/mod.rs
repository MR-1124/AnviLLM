//! The way to Auto tune: its button in the sidebar, which can be hidden, and its line in the
//! settings. Auto tune itself is another program, `tuner/`, and lies beside this one.

mod run;

use std::path::PathBuf;
use std::rc::Rc;

use slint::ComponentHandle;

use crate::app::{Shared, Timers};
use crate::connecting::{on, Handles};
use crate::engine::State;
use crate::finishing::stop_reply;
use crate::{cloud, menus, settings, status, AppWindow, Tune};

const PROGRAM: &str = if cfg!(windows) { "anvillm-tune.exe" } else { "anvillm-tune" };

#[derive(Default)]
pub struct Tuning {
    /// The user doesn't want the button in the sidebar.
    pub hidden: bool,
    /// Auto tune is open, and the model on this computer is not loaded meanwhile.
    pub running: bool,
}

fn program() -> Option<PathBuf> {
    let file = std::env::current_exe().ok()?.with_file_name(PROGRAM);
    file.is_file().then_some(file)
}

pub fn connect(to: &Handles) {
    let view = to.ui.global::<Tune>();
    view.set_here(program().is_some());
    view.set_hidden(to.app.borrow().tune.hidden);
    on!(to.Tune.on_open, |ui, app, timers| open(&ui, &app));
    on!(to.Tune.on_hide, |ui, app, timers| {
        hide(&ui, &app, true);
        menus::say(&ui, &app, "Auto tune is still in the settings, under Model");
    });
    on!(to.Tune.on_show_again, |ui, app, timers| hide(&ui, &app, false));
}

fn hide(ui: &AppWindow, app: &Shared, hidden: bool) {
    let app = &mut *app.borrow_mut();
    app.tune.hidden = hidden;
    app.save_list();
    ui.global::<Tune>().set_hidden(hidden);
}

/// The model gives its memory back first. Then the other program starts.
fn open(ui: &AppWindow, app: &Shared) {
    let Some(program) = program().filter(|_| !app.borrow().tune.running) else {
        return;
    };
    if app.borrow().busy {
        return menus::say(ui, app, "Wait for the answer or stop it before you start Auto tune");
    }
    settings::close(ui, app);
    {
        let app = &mut *app.borrow_mut();
        app.model.replace(Box::new(run::Running { program }));
        app.tune.running = true;
        app.notice = Some("Auto tune is open. The model is reloaded when you close it.".to_owned());
    }
    ui.global::<Tune>().set_running(true);
    status::refresh(ui, app);
}

/// Called every second while it is open. Brings the model back once it was closed.
pub fn look(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    let problem = match app.borrow().model.state() {
        State::Failed(problem) if app.borrow().tune.running => problem,
        _ => return,
    };
    app.borrow_mut().tune.running = false;
    ui.global::<Tune>().set_running(false);
    // A message that was sent meanwhile was for a model that is not there.
    stop_reply(ui, app, timers);
    cloud::come_back(ui, app, timers);
    if problem != run::CLOSED {
        app.borrow_mut().notice = Some(problem);
        status::refresh(ui, app);
    }
}
