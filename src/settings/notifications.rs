//! The section for notifications.

use slint::ComponentHandle;

use crate::app::Shared;
use crate::connecting::{on, Handles};
use crate::{notify, AppWindow, NotificationSettings};

pub fn connect(to: &Handles) {
    on!(to.NotificationSettings.on_toggled, |ui, app, timers| {
        notify::switch(&ui, &app);
        show(&ui, &app);
    });
}

pub fn show(ui: &AppWindow, app: &Shared) {
    ui.global::<NotificationSettings>().set_on(app.borrow().notify.on);
}
