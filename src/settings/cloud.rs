//! The section that lists the cloud models. Their own window (`src/cloud/settings.rs`) opens above it.

use slint::{ComponentHandle, ModelRc};

use crate::app::Shared;
use crate::connecting::{on, Handles};
use crate::{cloud, AppWindow, CloudLine, CloudList};

pub fn connect(to: &Handles) {
    on!(to.CloudList.on_edit, |ui, app, timers, at| {
        if is_free(&ui, &app) {
            cloud::settings::open(&ui, &app, usize::try_from(at).ok());
        }
    });
    on!(to.CloudList.on_delete, |ui, app, timers, at| {
        if is_free(&ui, &app) {
            cloud::settings::delete(&ui, &app, &timers, at as usize);
        }
    });
}

/// Says why not when a model is writing.
fn is_free(ui: &AppWindow, app: &Shared) -> bool {
    let busy = app.borrow().busy;
    let problem = if busy { "Wait for the answer or stop it before you change the model." } else { "" };
    ui.global::<CloudList>().set_problem(problem.into());
    !busy
}

pub fn show(ui: &AppWindow, app: &Shared) {
    let cloud = &app.borrow().cloud;
    let lines: Vec<_> = cloud
        .services
        .iter()
        .enumerate()
        .map(|(at, service)| CloudLine {
            name: service.name.as_str().into(),
            about: format!("{} at {}", service.model, service.host()).into(),
            used: cloud.active == Some(at),
        })
        .collect();
    ui.global::<CloudList>().set_problem(Default::default());
    ui.global::<CloudList>().set_models(ModelRc::from(lines.as_slice()));
}
