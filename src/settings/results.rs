//! The section for what happens with finished work.

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::Shared;
use crate::connecting::{on, Handles};
use crate::tools::{self, Opening};
use crate::page_check::getting;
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
    on!(to.ResultSettings.on_check_pages, |ui, app, timers| {
        {
            let app = &mut *app.borrow_mut();
            app.page_check.on = !app.page_check.on;
            app.save_list();
        }
        show(&ui, &app);
    });
    on!(to.ResultSettings.on_browser_moved, |ui, app, timers| show_browser(&ui, &app));
    on!(to.ResultSettings.on_browser_pressed, |ui, app, timers| {
        getting::press(&ui, &app);
        show_browser(&ui, &app);
    });
    on!(to.ResultSettings.on_browser_remove, |ui, app, timers| {
        getting::remove(&app);
        show_browser(&ui, &app);
    });
}

pub fn show(ui: &AppWindow, app: &Shared) {
    let settings = ui.global::<ResultSettings>();
    settings.set_opening(tools::opening().name().into());
    settings.set_checks_pages(app.borrow().page_check.on);
    show_browser(ui, app);
}

fn show_browser(ui: &AppWindow, app: &Shared) {
    let settings = ui.global::<ResultSettings>();
    let (line, problem) = app.borrow_mut().browser_line();
    settings.set_has_browser(getting::program().is_some());
    settings.set_browser_about(line.about.into());
    settings.set_browser_problem(problem.into());
    settings.set_browser_button(line.button.into());
    settings.set_browser_can_go(line.can_remove);
}
