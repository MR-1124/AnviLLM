//! The section for what happens with finished work.

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::Shared;
use crate::connecting::{on, Handles};
use crate::tools::{self, Opening};
use crate::{AppWindow, ResultSettings};

pub fn connect(to: &Handles) {
    let names = Opening::ALL.map(|one| SharedString::from(one.name()));
    to.ui.global::<ResultSettings>().set_choices(ModelRc::new(VecModel::from(names.to_vec())));
    on!(to.ResultSettings.on_pick, |ui, app, timers, name| {
        let Some(opening) = Opening::named(&name) else { return };
        tools::set_opening(opening);
        app.borrow_mut().save_list();
        show(&ui, &app);
    });
}

pub fn show(ui: &AppWindow, _app: &Shared) {
    ui.global::<ResultSettings>().set_opening(tools::opening().name().into());
}
