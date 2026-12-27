//! The section for how the window looks.

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::app::Shared;
use crate::connecting::{on, Handles};
use crate::conversation::refresh;
use crate::fonts::{self, Font, FONTS};
use crate::zoom::{self, TextSize};
use crate::{forge, tips, AppWindow, AppearanceSettings};

pub fn connect(to: &Handles) {
    on!(to.AppearanceSettings.on_toggle_forge, |ui, app, timers| {
        forge::switch(&ui, &app);
        show(&ui, &app);
    });
    on!(to.AppearanceSettings.on_toggle_tips, |ui, app, timers| {
        tips::switch(&ui, &app);
        show(&ui, &app);
    });
    on!(to.AppearanceSettings.on_toggle_paths, |ui, app, timers| {
        {
            let app = &mut *app.borrow_mut();
            app.brain.show_paths(!app.brain.has_paths());
            app.save_list();
        }
        show(&ui, &app);
    });
    on!(to.AppearanceSettings.on_pick_size, |ui, app, timers, name| {
        let Some(size) = TextSize::named(&name) else { return };
        {
            let app = &mut *app.borrow_mut();
            app.text_size = size;
            app.save_list();
        }
        zoom::apply(&ui, size);
        show(&ui, &app);
    });
    on!(to.AppearanceSettings.on_pick_font, |ui, app, timers, name| {
        fonts::pick(Font::named(&name));
        ui.set_text_font(fonts::face().family.into());
        {
            let app = &mut *app.borrow_mut();
            app.transcript.lay_out_again();
            app.save_list();
        }
        refresh(&ui, &app);
        show(&ui, &app);
    });
}

pub fn show(ui: &AppWindow, app: &Shared) {
    let page = ui.global::<AppearanceSettings>();
    let app = app.borrow();
    page.set_forge(app.forge.on);
    page.set_paths(app.brain.has_paths());
    page.set_tips(!app.tips_off);
    page.set_sizes(words(TextSize::names()));
    page.set_size(app.text_size.name().into());
    page.set_fonts(words(FONTS.iter().filter(|font| font.is_here()).map(|font| font.name)));
    page.set_font(fonts::picked().name.into());
}

fn words<'a>(all: impl Iterator<Item = &'a str>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from_iter(all.map(SharedString::from)))
}
