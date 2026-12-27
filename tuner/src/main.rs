//! Auto tune: finds a model for this computer, sets everything for it, and finds the fastest
//! settings for AnviLLM. See README.md.
//!
//! The program starts itself once more for every measurement, because the engine takes its number
//! of threads only once, and so that each one begins with an empty graphics card.

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod child;
mod computer;
mod from_strata;
#[cfg(feature = "strata")]
mod measure;
mod plan;
mod power;
mod saved;
mod setup;
mod share;
mod simulated;
mod speeds;
#[cfg(feature = "strata")]
mod texts;
mod top_bar;
mod window;

// The same list of settings and the same file as the window.
#[allow(unused_imports, dead_code)]
#[path = "../../src/options/mod.rs"]
mod options;
// The notes about loaded files, which the window reads when it is uninstalled.
#[path = "../../src/downloads.rs"]
mod downloads;
#[cfg(windows)]
#[path = "../../src/frame.rs"]
mod frame;
#[cfg(windows)]
#[path = "../../src/icon.rs"]
mod icon;
#[path = "../../src/palette.rs"]
mod palette;
#[cfg(feature = "strata")]
#[allow(dead_code)]
#[path = "../../src/engine/strata/settings.rs"]
mod settings;

slint::include_modules!();

fn main() {
    if child::is_one() {
        return child::work();
    }
    if let Err(problem) = window::run() {
        eprintln!("Auto tune could not be opened: {problem}");
        std::process::exit(1);
    }
}
