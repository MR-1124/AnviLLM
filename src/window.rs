//! Connects the window's buttons, keys and mouse to what they do.

use std::rc::Rc;
use std::time::Duration;

#[cfg(windows)]
use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, ModelRc, TimerMode};

use crate::app::{Shared, Timers};
use crate::connecting::{on, Handles};
use crate::conversation::{drag_selection, fold, press, refresh, scroll_to, toggle_thoughts};
use crate::finishing::stop_reply;
use crate::side_panel::refresh_sidebar;
use crate::transcript::Action;
use crate::{
    attaching, brain_panel, cloud, context, finishing, keys, logo, menus, message_bar, notes, pasting, project_settings, projects,
    results, search, settings, side_panel, status, tips, tooling, tune, undoing, unloading, viewer, waiting,
    AppWindow,
};

pub fn connect(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    {
        let app = app.borrow();
        ui.set_panels(ModelRc::from(app.panels.clone()));
        ui.set_runs(ModelRc::from(app.runs.clone()));
        ui.set_chips(ModelRc::from(app.chips.clone()));
        ui.set_shapes(ModelRc::from(app.shapes.clone()));
        ui.set_thumbs(ModelRc::from(app.thumbs.clone()));
    }
    #[cfg(not(windows))]
    ui.set_window_icon(logo::window_icon());
    ui.set_logo(logo::name());
    ui.set_version(concat!("AnviLLM ", env!("CARGO_PKG_VERSION")).into());
    ui.set_native_frame(cfg!(windows));

    let handles = Handles { ui, app, timers };
    menus::connect(&handles);
    side_panel::connect(&handles);
    tune::connect(&handles);
    unloading::connect(&handles);
    brain_panel::connect(&handles);
    connect_chats(&handles);
    connect_conversation(&handles);
    connect_window(&handles);
    viewer::connect(ui, app);
    crate::about::connect(ui);
    crate::updates::connect(ui);
    message_bar::connect(ui, app, timers);
    context::connect(ui, app);
    project_settings::connect(ui, app);
    cloud::settings::connect(ui, app, timers);
    settings::connect(ui, app, timers);
    tooling::show_mode(ui, app);
    menus::show_effort(ui, app);
    tips::show_switch(ui, app);
    notes::prepare(ui, app);
    status::keep_up_to_date(ui, app, timers);
    #[cfg(windows)]
    {
        let weak = ui.as_weak();
        let _ = slint::spawn_local(async move {
            let ui = weak.unwrap();
            if ui.window().winit_window().await.is_ok() {
                attach_frame(&ui);
            }
        });
    }
}

fn connect_chats(to: &Handles) {
    on!(to.on_send, |ui, app, timers, text| menus::send(&ui, &app, &timers, &text));
    on!(to.on_typed, |ui, app, timers, text| menus::typed(&ui, &app, &text));
    on!(to.on_take_back, |ui, app, timers| {
        waiting::give_back(&ui, &app);
        ui.invoke_focus_input();
    });
    on!(to.on_search, |ui, app, timers, text| search::typed(&ui, &app, &text));
    on!(to.on_search_ready, |ui, app, timers| search::find(&ui, &app));
    on!(to.on_stop, |ui, app, timers| stop_reply(&ui, &app, &timers));
    on!(to.on_attachments_ready, |ui, app, timers| {
        attaching::collect(&ui, &app);
        if let Some(text) = attaching::held(&ui, &app) {
            menus::send(&ui, &app, &timers, &text);
        }
    });
    on!(to.on_remove_attached, |ui, app, timers, at| attaching::remove(&ui, &app, at as usize));
    on!(to.on_unfold_pasted, |ui, app, timers, at| pasting::unfold(&ui, &app, at as usize));
    on!(to.on_change_folder, |ui, app, timers| projects::change_folder(&ui, &app));
    on!(to.on_side_resized, |ui, app, timers| {
        refresh_sidebar(&ui, &app);
    });
}

fn connect_conversation(to: &Handles) {
    on!(to.on_scrolled, |ui, app, timers, delta| scroll_to(&ui, &app, None, delta));
    on!(to.on_scroll_to, |ui, app, timers, to| scroll_to(&ui, &app, Some(to), 0.0));
    on!(to.on_chat_resized, |ui, app, timers| {
        app.borrow_mut().transcript.set_width(ui.get_chat_width());
        ui.set_is_maximized(ui.window().is_maximized());
        refresh(&ui, &app);
    });
    on!(to.on_press, |ui, app, timers, x, y| press(&ui, &app, x, y));
    on!(to.on_drag, |ui, app, timers, x, y| {
        if app.borrow().dragging {
            app.borrow_mut().pointer = (x, y);
            drag_selection(&ui, &app);
            // Keep scrolling while the pointer rests outside the conversation.
            if !timers.drag.running() {
                let (weak, app) = (ui.as_weak(), app.clone());
                timers.drag.start(TimerMode::Repeated, Duration::from_millis(30), move || {
                    drag_selection(&weak.unwrap(), &app);
                });
            }
        }
    });
    on!(to.on_release, |_ui, app, timers| {
        app.borrow_mut().dragging = false;
        timers.drag.stop();
    });
    on!(to.on_chip, |ui, app, timers, block, button| {
        let action = app.borrow().transcript.action(block as usize, button);
        match action {
            Some(Action::Thoughts(message)) => toggle_thoughts(&ui, &app, message),
            Some(Action::Copy(text)) => {
                ui.invoke_copy_text(text.into());
                ui.set_copied_block(block);
                let weak = ui.as_weak();
                timers.copied.start(TimerMode::SingleShot, Duration::from_secs(2), move || {
                    weak.unwrap().set_copied_block(-1);
                });
            }
            Some(Action::Answer(answer)) => {
                tooling::answer(&ui, &app, &timers, answer);
            }
            Some(Action::Fold(place)) => fold(&ui, &app, place),
            Some(Action::Open(at)) => results::open(&ui, &app, at),
            Some(Action::Undo { message, file }) => undoing::turn(&ui, &app, message, file),
            Some(Action::GoOn) => finishing::go_on(&ui, &app, &timers),
            None => {}
        }
        ui.invoke_focus_input();
    });
}

fn connect_window(to: &Handles) {
    on!(to.on_shortcut, |ui, app, timers, event| keys::pressed(&ui, &app, &timers, &event));
    on!(to.on_minimize_window, |ui, _app, timers| ui.window().set_minimized(true));
    on!(to.on_maximize_window, |ui, _app, timers| toggle_maximized(&ui));
    on!(to.on_close_window, |_ui, _app, timers| {
        let _ = slint::quit_event_loop();
    });

}

#[cfg(windows)]
fn attach_frame(ui: &AppWindow) {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = ui.window().with_winit_window(|window| match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    });
    let Some(Some(handle)) = handle else {
        return;
    };
    let weak = ui.as_weak();
    let bar = ui.global::<crate::TopBar>();
    let buttons = crate::frame::Buttons { left: bar.get_left_buttons(), right: bar.get_right_buttons() };
    crate::frame::attach(handle, buttons, crate::zoom::scale, move |event| {
        // The message can arrive in the middle of a Slint call, so answer from the event loop.
        let _ = weak.upgrade_in_event_loop(move |ui| match event {
            crate::frame::Event::MaximizeHover(hover) => ui.set_maximize_hover(hover),
            crate::frame::Event::MaximizeClick => toggle_maximized(&ui),
        });
    });
}

fn toggle_maximized(ui: &AppWindow) {
    let maximized = !ui.window().is_maximized();
    ui.window().set_maximized(maximized);
    ui.set_is_maximized(maximized);
}
