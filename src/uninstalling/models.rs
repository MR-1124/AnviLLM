//! The models that Auto tune has loaded. Since 0.42.0 it notes every file (`downloads.rs`). Before
//! that it left no notes, so files with the name and the size of one in its list count too, but
//! only in a folder with the name that Auto tune itself suggests. A model that the user has brought
//! is never among them.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::place::{self, Places};
use crate::downloads::{self, Download};
use crate::options::Options;

/// As in `tuner/src/setup/disk.rs`.
pub const FOLDER: &str = "AnviLLM models";

#[derive(Deserialize)]
struct List {
    models: Vec<Model>,
}

#[derive(Deserialize)]
struct Model {
    model: Vec<File>,
    pictures: Option<File>,
}

#[derive(Deserialize)]
struct File {
    save_as: String,
    bytes: u64,
}

fn in_list() -> Vec<File> {
    let list: List = serde_json::from_str(include_str!("../../tuner/data/models.json")).expect("Auto tune's list is right, see its test");
    list.models.into_iter().flat_map(|model| model.model.into_iter().chain(model.pictures)).collect()
}

/// The user's own folder, the top of each drive, and where the model in use lies.
pub fn usual_folders() -> Vec<PathBuf> {
    let mut all: BTreeSet<PathBuf> = std::env::home_dir().map(|home| home.join(FOLDER)).into_iter().collect();
    if cfg!(windows) {
        all.extend((b'A'..=b'Z').map(|letter| PathBuf::from(format!("{}:\\", letter as char)).join(FOLDER)));
    }
    let model = Options::read().ok().and_then(|options| options.path("model"));
    all.extend(model.and_then(|file| file.parent().map(Path::to_path_buf)).filter(|folder| folder.ends_with(FOLDER)));
    all.into_iter().collect()
}

/// A download that is not done has its name with a number, `.part`, and notes with one more ending.
fn is_part_of(name: &str, whole: &str) -> bool {
    let rest = name.strip_prefix(whole).and_then(|rest| rest.strip_prefix('.')).and_then(|rest| rest.split_once('.'));
    rest.is_some_and(|(number, ending)| {
        number.len() == 16 && number.bytes().all(|sign| sign.is_ascii_hexdigit()) && ["part", "part.json", "part.new"].contains(&ending)
    })
}

fn there(download: &Download) -> Vec<PathBuf> {
    let (Some(folder), Some(whole)) = (download.file.parent(), download.file.file_name().and_then(|name| name.to_str())) else {
        return Vec::new();
    };
    // A file of another size was put there by someone else.
    let right = |file: &Path| std::fs::metadata(file).is_ok_and(|about| about.len() == download.bytes);
    let found = place::files(folder, |name| name == whole || is_part_of(name, whole));
    found.into_iter().filter(|file| file.file_name().is_some_and(|name| name != whole) || right(file)).collect()
}

pub fn files(places: &Places) -> Vec<PathBuf> {
    let mut all = downloads::read(&places.downloads);
    let known = in_list();
    for folder in places.model_folders.iter().filter(|folder| folder.is_dir()) {
        all.extend(known.iter().map(|file| Download { file: folder.join(&file.save_as), bytes: file.bytes }));
    }
    let files: BTreeSet<PathBuf> = all.iter().flat_map(there).collect();
    files.into_iter().collect()
}

pub fn delete(places: &Places) -> Vec<String> {
    let files = files(places);
    let left = place::delete(&files);
    let folders: BTreeSet<&Path> = files.iter().filter_map(|file| file.parent()).collect();
    for folder in folders.into_iter().filter(|folder| folder.ends_with(FOLDER)) {
        // Refused when something else lies there.
        let _ = std::fs::remove_dir(folder);
    }
    if left.is_empty() {
        let _ = std::fs::remove_file(&places.downloads);
    }
    left
}
