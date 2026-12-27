//! About: the version, who made AnviLLM and what it is made of. Nothing here goes online by
//! itself; the links in `ui/about.slint` open in the browser when they are clicked.

mod credits;
mod licenses;
mod maker;
#[cfg(test)]
mod tests;

pub use licenses::text as all_licenses;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{menus, About, AppWindow};
use crate::app::Shared;

pub fn connect(ui: &AppWindow) {
    let weak = ui.as_weak();
    ui.global::<About>().on_close(move || close(&weak.unwrap()));
    let weak = ui.as_weak();
    ui.global::<About>().on_open_licenses(move || {
        let problem = licenses::open().err().map(|error| format!("The licenses could not be opened: {error}"));
        weak.unwrap().global::<About>().set_problem(problem.unwrap_or_default().into());
    });
}

pub fn open(ui: &AppWindow, app: &Shared) {
    menus::close(ui, app);
    let about = ui.global::<About>();
    about.set_maker(maker::NAME.into());
    about.set_license(maker::LICENSE.into());
    about.set_donate(maker::DONATE.into());
    about.set_credits(ModelRc::new(VecModel::from(credits::list())));
    about.set_problem("".into());
    about.set_shown(true);
}

pub fn close(ui: &AppWindow) {
    let about = ui.global::<About>();
    about.set_shown(false);
    // Only needed while it is seen.
    about.set_credits(ModelRc::default());
    ui.invoke_focus_input();
}
