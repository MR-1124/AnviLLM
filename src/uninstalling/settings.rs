//! The settings of the window and of the models, and the start text that makes the
//! next start faster. The hidden browser of the page check goes with them: the user has loaded it with
//! a button there.

use std::path::PathBuf;

use super::chats;
use super::place::{self, Places};
use crate::page_check::getting;

const BESIDE_PROGRAM: [&str; 3] = ["anvillm-model", "anvillm-other-models", "anvillm-tune"];

/// The list of MCP servers. Their secret values go with the saved keys.
const MCP: [&str; 3] = [crate::mcp::FILE, "mcp.broken.json", "mcp.new"];

pub fn files(places: &Places) -> Vec<PathBuf> {
    let beside = places.model_settings.parent().map(|folder| {
        let ours = |name: &str| name.rsplit_once('.').is_some_and(|(name, ending)| BESIDE_PROGRAM.contains(&name) && ["json", "new"].contains(&ending));
        place::files(folder, ours)
    });
    let start_text = |name: &str| name.starts_with("start-text-") && [".bin", ".key"].iter().any(|ending| name.ends_with(ending));
    let mut all = beside.unwrap_or_default();
    all.extend(place::files(&places.saved, start_text));
    all.extend(place::files(&places.saved, |name| MCP.contains(&name)));
    all
}

/// Nothing else is in that folder. A link to somewhere else is not ours.
fn browser(places: &Places) -> Option<PathBuf> {
    let folder = places.saved.join(getting::FOLDER);
    folder.symlink_metadata().is_ok_and(|about| about.is_dir()).then_some(folder)
}

pub fn browser_bytes(places: &Places) -> u64 {
    fn all(folder: PathBuf) -> u64 {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        entries.map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => all(entry.path()),
            _ => entry.metadata().map_or(0, |about| about.len()),
        }).sum()
    }
    browser(places).map_or(0, all)
}

/// Also for the user who has only changed the window, whose settings lie in the list.
pub fn exist(places: &Places) -> bool {
    places.saved.join("list.json").is_file() || !files(places).is_empty() || browser(places).is_some()
}

pub fn delete(places: &Places) -> Vec<String> {
    let mut left = place::delete(&files(places));
    left.extend(chats::delete_settings_in_list(places));
    if let Some(folder) = browser(places) {
        left.extend(std::fs::remove_dir_all(&folder).err().map(|error| format!("{} ({error})", folder.display())));
    }
    left
}
