//! The system's windows for choosing folders and files. They run beside this window, so a
//! reply goes on being written.

use std::future::Future;
use std::path::PathBuf;

use crate::AppWindow;

#[cfg(windows)]
mod system {
    use super::*;
    use slint::ComponentHandle;

    fn dialog(ui: &AppWindow, title: &str) -> rfd::AsyncFileDialog {
        rfd::AsyncFileDialog::new().set_title(title).set_parent(&ui.window().window_handle())
    }

    pub fn folder(ui: &AppWindow) -> impl Future<Output = Option<PathBuf>> {
        let answer = dialog(ui, "Choose the project's folder").pick_folder();
        async move { answer.await.map(|folder| folder.path().to_owned()) }
    }

    pub fn model_file(ui: &AppWindow, title: &str) -> impl Future<Output = Option<PathBuf>> {
        let answer = dialog(ui, title).add_filter("GGUF", &["gguf"]).pick_file();
        async move { answer.await.map(|file| file.path().to_owned()) }
    }

    pub fn files(ui: &AppWindow) -> impl Future<Output = Vec<PathBuf>> {
        let answer = dialog(ui, "Add pictures or text files").pick_files();
        async move {
            let files = answer.await.unwrap_or_default();
            files.iter().map(|file| file.path().to_owned()).collect()
        }
    }
}

/// Only Windows has the dialogs. Elsewhere, for trying the window out, variables stand in.
#[cfg(not(windows))]
mod system {
    use super::*;

    pub fn folder(_ui: &AppWindow) -> impl Future<Output = Option<PathBuf>> {
        std::future::ready(std::env::var_os("ANVILLM_FOLDER").map(PathBuf::from))
    }

    pub fn model_file(_ui: &AppWindow, _title: &str) -> impl Future<Output = Option<PathBuf>> {
        std::future::ready(std::env::var_os("ANVILLM_MODEL_FILE").map(PathBuf::from))
    }

    pub fn files(_ui: &AppWindow) -> impl Future<Output = Vec<PathBuf>> {
        let files = std::env::var_os("ANVILLM_FILES").unwrap_or_default();
        std::future::ready(std::env::split_paths(&files).collect())
    }
}

pub use system::{files, folder, model_file};
