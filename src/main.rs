//! AnviLLM's window. See docs/CODE.md.

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod about;
mod app;
mod attaching;
mod base64;
mod brain;
mod brain_panel;
mod chat;
mod clock;
mod cloud;
mod connecting;
mod context;
mod conversation;
mod cost;
mod demo;
mod dialogs;
mod documents;
mod downloads;
mod editing;
mod effort;
mod encoding;
mod ending;
mod pulse;
mod engine;
mod exchange;
mod experts;
mod fence;
mod files;
mod finishing;
mod fonts;
mod forge;
mod formulas;
#[cfg(windows)]
mod frame;
mod instructions;
#[cfg(windows)]
mod icon;
mod keys;
mod loading;
mod logo;
mod markdown;
mod mcp;
mod measure;
mod memory;
mod menus;
mod message_bar;
mod new_tools;
mod notes;
mod notify;
mod only_one;
mod options;
mod page_check;
mod palette;
mod pasting;
mod pictures;
#[cfg(windows)]
mod placement;
mod pointer;
mod problem;
mod program_family;
mod project_settings;
mod projects;
mod reading_ahead;
mod renaming;
mod replying;
mod results;
mod save_chat;
mod script;
mod scrolling;
mod search;
mod settings;
mod side_panel;
mod sidebar;
mod skills;
mod stats;
mod status;
mod storage;
mod thinking;
mod tidy;
mod tips;
mod tooling;
mod tools;
mod transcript;
mod tune;
mod undoing;
mod uninstalling;
mod unloading;
mod updates;
mod viewer;
mod waiting;
mod wakeups;
mod welcome;
mod window;
#[cfg(windows)]
mod windows_job;
mod zoom;

use std::rc::Rc;

use slint::ComponentHandle;

use app::Contents;

slint::include_modules!();

fn main() {
    // Before crashes are shown: a damaged document is no reason for a message of its own.
    if documents::done_if_asked() {
        return;
    }
    problem::show_crashes();
    if uninstalling::done_if_asked() || options::show_if_asked(about::all_licenses) {
        return;
    }
    if let Err(error) = run() {
        problem::show(&format!("The window could not be opened.\n\n{error}"));
        std::process::exit(1);
    }
}

fn run() -> Result<(), slint::PlatformError> {
    let backend = slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into());
    #[cfg(windows)]
    let backend = backend.with_winit_window_attributes_hook(|attributes| {
        use slint::winit_030::winit::platform::windows::{
            CornerPreference, WindowAttributesExtWindows,
        };
        attributes
            .with_undecorated_shadow(true)
            .with_corner_preference(CornerPreference::Round)
    });
    backend.with_winit_custom_application_handler(wakeups::Watcher).select()?;

    let fonts = fonts::load();
    let state = argument("--state");
    let extra_chats = argument("--chats").and_then(|count| count.parse().ok());
    // `--state` is for measuring and `--chats 5000` shows that long lists stay cheap.
    let contents = match (&state, extra_chats) {
        (None, None) => Contents::Own,
        _ => Contents::Examples { extra_chats: extra_chats.unwrap_or(0) },
    };
    // Before anything is read or loaded.
    let held = match (&contents, storage::Storage::default_folder()) {
        (Contents::Own, Some(folder)) => only_one::hold(&folder),
        _ => Some(only_one::Held::nothing()),
    };
    let Some(_held) = held else {
        problem::tell(only_one::OPEN_ALREADY);
        return Ok(());
    };
    let app = app::build(fonts, contents);
    let timers = Rc::default();
    #[cfg(windows)]
    let screen = placement::scale();
    #[cfg(not(windows))]
    let screen = 1.0;
    zoom::prepare(app.borrow().text_size, screen);
    let ui = AppWindow::new()?;
    ui.global::<Theme>().set_colors(palette::COLORS);
    ui.set_text_font(fonts::face().family.into());
    #[cfg(windows)]
    placement::center(&ui);
    window::connect(&ui, &app, &timers);
    pointer::watch(&ui, &app);
    let state = state.unwrap_or_default();
    measure::enter(&state, &ui, &app, &timers);
    if let Some(file) = argument("--report") {
        cost::report(file, state, &timers);
    }
    let result = ui.run();
    notify::seen();
    // Keep what was written so far, and let the model give its memory back.
    finishing::stop_reply(&ui, &app, &timers);
    mcp::stop_all();
    let finished = app.borrow_mut().model.close();
    if !finished && result.is_ok() {
        ending::at_once();
    }
    result
}

fn argument(name: &str) -> Option<String> {
    std::env::args().skip_while(|argument| argument != name).nth(1)
}
