//! The system's window for choosing where a model goes.

use std::path::PathBuf;

use slint::ComponentHandle;

use crate::TuneWindow;

#[cfg(windows)]
pub fn ask(ui: &TuneWindow) -> Result<Option<PathBuf>, String> {
    Ok(rfd::FileDialog::new().set_title("Choose a folder for the model").set_parent(&ui.window().window_handle()).pick_folder())
}

/// Over D-Bus, or with zenity. Without either it comes back at once, faster than anybody can choose.
#[cfg(not(windows))]
pub fn ask(ui: &TuneWindow) -> Result<Option<PathBuf>, String> {
    let before = std::time::Instant::now();
    let folder = rfd::FileDialog::new().set_title("Choose a folder for the model").set_parent(&ui.window().window_handle()).pick_folder();
    if folder.is_none() && before.elapsed() < std::time::Duration::from_millis(150) {
        return Err("Your desktop has no window for choosing folders. Install xdg-desktop-portal-gtk or zenity".to_owned());
    }
    Ok(folder)
}
