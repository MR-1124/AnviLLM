//! The section for things that most people never need to change.

use slint::ComponentHandle;

use crate::app::Shared;
use crate::connecting::{on, Handles};
use crate::{AppWindow, AdvancedSettings};

pub fn connect(to: &Handles) {
    on!(to.AdvancedSettings.on_toggled, |ui, app, timers| {
        {
            let app = &mut *app.borrow_mut();
            app.room_early = !app.room_early;
            app.save_list();
        }
        show(&ui, &app);
    });
}

pub fn show(ui: &AppWindow, app: &Shared) {
    ui.global::<AdvancedSettings>().set_room_early(app.borrow().room_early);
}
