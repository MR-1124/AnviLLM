//! Pictures in messages, and their files beside the saved chats.

use std::path::{Path, PathBuf};

use slint::Image;

use crate::app::App;
use crate::storage::new_id;

mod blind;
pub mod clipboard;
#[cfg(not(windows))]
mod clipboard_linux;
mod prepare;

pub use prepare::{fitting, prepare, small_image, Prepared, Source};

pub const ENDINGS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "bmp"];

/// A picture that belongs to a message.
#[derive(Clone, PartialEq)]
pub struct Picture {
    /// Name of its file, such as `01a2.png`.
    pub name: String,
    /// Shown in the chat.
    pub small: Image,
}

impl App {
    /// Put a picture beside the saved chats, so a message can have it.
    pub fn keep_picture(&mut self, picture: &Prepared) -> Option<Picture> {
        let name = format!("{}.{}", new_id(), picture.ending);
        match save(&self.picture_folder(), &name, picture) {
            Ok(()) => Some(Picture { name, small: picture.image() }),
            Err(error) => {
                self.save_problem = Some(format!("Picture not added: {error}"));
                None
            }
        }
    }

    /// Without saved chats, pictures still need a place where the model can read them.
    pub fn picture_folder(&self) -> PathBuf {
        match &self.storage {
            Some(storage) => storage.pictures(),
            None => std::env::temp_dir().join("anvillm-window"),
        }
    }
}

fn save(folder: &Path, name: &str, picture: &Prepared) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    std::fs::write(folder.join(name), &picture.bytes)?;
    std::fs::write(folder.join(small_name(name)), picture.small_png()?)
}

fn small_name(name: &str) -> String {
    format!("{name}.small")
}

/// A saved picture again. A missing file leaves an empty place instead of losing the chat.
pub fn load(folder: &Path, name: String) -> Picture {
    let small = std::fs::read(folder.join(small_name(&name))).ok();
    let small = small.and_then(|bytes| prepare::small_image(&bytes)).unwrap_or_default();
    Picture { name, small }
}

pub fn delete(folder: &Path, name: &str) {
    for name in [name.to_owned(), small_name(name)] {
        let _ = std::fs::remove_file(folder.join(name));
    }
}
