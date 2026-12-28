//! The system's windows for choosing folders and files. They run beside this window, so a
//! reply goes on being written. On Linux they come from the desktop (its "portal", or zenity).

use std::future::Future;
use std::path::PathBuf;

use slint::ComponentHandle;

use crate::app::Shared;
use crate::{menus, AppWindow};

#[cfg(target_os = "linux")]
mod missing;

fn dialog(ui: &AppWindow, title: &str) -> rfd::AsyncFileDialog {
    rfd::AsyncFileDialog::new().set_title(title).set_parent(&ui.window().window_handle())
}

/// Says that there is no such window, where the user is looking.
pub trait Say: FnOnce(&AppWindow, &Shared, &str) {}
impl<T: FnOnce(&AppWindow, &Shared, &str)> Say for T {}

/// Windows always has these windows. A Linux desktop can be without them.
#[cfg(not(target_os = "linux"))]
fn watched<T>(
    _: &AppWindow,
    _: &Shared,
    _: impl Say,
    answer: impl Future<Output = Option<T>>,
) -> impl Future<Output = Option<T>> {
    answer
}
#[cfg(target_os = "linux")]
use missing::watched;

pub fn folder(ui: &AppWindow, app: &Shared) -> impl Future<Output = Option<PathBuf>> {
    let answer = watched(ui, app, menus::say, dialog(ui, "Choose the project folder").pick_folder());
    async move { answer.await.map(|folder| folder.path().to_owned()) }
}

pub fn model_file(ui: &AppWindow, app: &Shared, title: &str, say: impl Say) -> impl Future<Output = Option<PathBuf>> {
    let answer = watched(ui, app, say, dialog(ui, title).add_filter("GGUF", &["gguf"]).pick_file());
    async move { answer.await.map(|file| file.path().to_owned()) }
}

/// Where to save a chat. Every system asks here before a file is replaced.
pub fn save_as(ui: &AppWindow, app: &Shared, name: &str) -> impl Future<Output = Option<PathBuf>> {
    let window = dialog(ui, "Save chat as").set_file_name(name).add_filter("Markdown", &["md"]);
    let answer = watched(ui, app, menus::say, window.save_file());
    async move { answer.await.map(|file| file.path().to_owned()) }
}

pub fn files(ui: &AppWindow, app: &Shared) -> impl Future<Output = Vec<PathBuf>> {
    let answer = watched(ui, app, menus::say, dialog(ui, "Add images, text files or documents").pick_files());
    async move {
        let files = answer.await.unwrap_or_default();
        files.iter().map(|file| file.path().to_owned()).collect()
    }
}
