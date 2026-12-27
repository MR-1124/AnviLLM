//! How long the model may work with its tools, in the section Advanced.

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::Shared;
use crate::connecting::{on, Handles};
use crate::tools::Limit;
use crate::{AppWindow, ToolLimitSettings};

pub fn connect(to: &Handles) {
    let names = Limit::ALL.map(|one| SharedString::from(one.name()));
    to.ui.global::<ToolLimitSettings>().set_choices(ModelRc::new(VecModel::from(names.to_vec())));
    on!(to.ToolLimitSettings.on_pick, |ui, app, timers, name| {
        let Some(limit) = Limit::named(&name) else { return };
        {
            let app = &mut *app.borrow_mut();
            app.tool_limit = limit;
            app.save_list();
        }
        show(&ui, &app);
    });
}

pub fn show(ui: &AppWindow, app: &Shared) {
    let limit = app.borrow().tool_limit;
    let settings = ui.global::<ToolLimitSettings>();
    settings.set_limit(limit.name().into());
    settings.set_endless(limit == Limit::None);
}
