//! What the page of the installer says about each box: how much there is, and where. A property
//! that is empty hides its box.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::place::{self, Places};
use super::{chats, models, settings};

/// The first two tell the installer to remove everything of the program, and to open that page first.
pub fn all(places: &Places) -> Vec<(&'static str, String)> {
    let mut all = vec![("REMOVE", "ALL".to_owned()), ("UNINSTALLER", "1".to_owned())];
    let count = chats::count(places);
    let files = chats::files(places);
    if !files.is_empty() {
        let many = if count == 1 { "1 chat".to_owned() } else { format!("{count} chats") };
        all.push(("CHATSFOUND", format!("{many}, {}, in {}", size(place::bytes(&files)), places.saved.display())));
    }
    if settings::exist(places) {
        let beside = places.model_settings.parent().unwrap_or(Path::new(""));
        let (own, browser) = (place::bytes(&settings::files(places)), settings::browser_bytes(places));
        // One line on the page.
        all.push(("SETTINGSFOUND", match browser {
            0 => format!("{}, in {} and with the chats", size(own), beside.display()),
            _ => format!("{} with the hidden browser, in {}", size(own + browser), beside.display()),
        }));
    }
    let files = models::files(places);
    if !files.is_empty() {
        all.push(("MODELSFOUND", format!("{}, in {}", size(place::bytes(&files)), folders(&files))));
    }
    all
}

fn folders(files: &[PathBuf]) -> String {
    let all: BTreeSet<_> = files.iter().filter_map(|file| file.parent()).map(|folder| folder.display().to_string()).collect();
    all.into_iter().collect::<Vec<_>>().join(" and ")
}

pub fn size(bytes: u64) -> String {
    match bytes {
        1_000_000_000.. => format!("{:.1} GB", bytes as f64 / 1e9),
        1_000_000.. => format!("{:.0} MB", bytes as f64 / 1e6),
        _ => format!("{} KB", bytes.div_ceil(1_000)),
    }
}
