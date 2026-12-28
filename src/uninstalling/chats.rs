//! The chats with their pictures and copies for undoing. The list of the chats is in one file with
//! the settings of the window (`storage/format.rs`), so each of the two boxes takes its part out.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::place::{self, Places};

/// The parts of `list.json` that belong to the chats. Everything else in it is a setting.
const OF_CHATS: [&str; 2] = ["projects", "chats"];
const VERSION: &str = "version";

/// The names that `storage::new_id` makes. Anything else was put there by someone else.
fn is_ours(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|sign| sign.is_ascii_hexdigit())
}

pub fn files(places: &Places) -> Vec<PathBuf> {
    let saved = &places.saved;
    let named = |name: &str, endings: &[&str]| name.split_once('.').is_some_and(|(id, ending)| is_ours(id) && endings.contains(&ending));
    let mut all = place::files(&saved.join("chats"), |name| named(name, &["json", "new"]));
    all.extend(place::files(&saved.join("pictures"), |name| named(name, &["png", "jpg", "png.small", "jpg.small"])));
    all.extend(place::files(&saved.join("undo"), |name| named(name, &["before", "after"])));
    all.extend(place::files(saved, |name| name == "list.broken.json"));
    all
}

pub fn count(places: &Places) -> usize {
    place::files(&places.saved.join("chats"), |name| name.strip_suffix(".json").is_some_and(is_ours)).len()
}

pub fn delete(places: &Places) -> Vec<String> {
    let mut left = place::delete(&files(places));
    let folders = ["chats", "pictures", "undo"].map(|name| places.saved.join(name));
    left.extend(place::unreadable(folders.iter().map(PathBuf::as_path)));
    left.extend(keep_in_list(places, |name| !OF_CHATS.contains(&name)));
    left
}

/// The other half, for `settings.rs`.
pub fn delete_settings_in_list(places: &Places) -> Vec<String> {
    keep_in_list(places, |name| OF_CHATS.contains(&name))
}

fn is_nothing(value: &Value) -> bool {
    value.as_array().is_some_and(Vec::is_empty) || value.is_null()
}

/// Takes everything else out of the list, and the whole file away when nothing is left in it.
fn keep_in_list(places: &Places, keep: impl Fn(&str) -> bool) -> Vec<String> {
    let file = places.saved.join("list.json");
    let new = file.with_extension("new");
    if !file.exists() {
        return place::delete(&[new]);
    }
    let change = |file: &Path| -> std::io::Result<()> {
        let mut list: Map<String, Value> = serde_json::from_slice(&std::fs::read(file)?)?;
        list.retain(|name, value| name == VERSION || (keep(name) && !is_nothing(value)));
        if list.len() <= 1 {
            return std::fs::remove_file(file);
        }
        std::fs::write(&new, serde_json::to_vec(&list)?)?;
        std::fs::rename(&new, file)
    };
    let changed = change(&file);
    let mut left = place::delete(&[new.clone()]);
    left.extend(changed.err().map(|error| format!("{} ({error})", file.display())));
    left
}
