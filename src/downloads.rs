//! Notes which model files Auto tune has loaded, so that uninstalling can offer to delete those and
//! never one that the user brought. Auto tune writes the notes (`tuner/`), and the window reads them
//! (`uninstalling`). They lie beside the chats, because the folder of the program goes away with it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Download {
    pub file: PathBuf,
    /// Of the whole file. Another file with its name has another size.
    pub bytes: u64,
    /// The whole file has its name. Until then only the part of it is ours, and a file with that name is
    /// the user's. Older notes don't say it, and theirs count as arrived.
    #[serde(default = "arrived")]
    pub arrived: bool,
}

fn arrived() -> bool {
    true
}

/// The user's folder for all versions of AnviLLM.
pub fn notes() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
    } else {
        PathBuf::from(std::env::var_os("HOME")?).join(".local/share")
    };
    Some(base.join("AnviLLM").join("downloaded-models.json"))
}

/// Nothing when there are no notes, or none that can be read.
pub fn read(notes: &Path) -> Vec<Download> {
    std::fs::read(notes).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
}

/// Written before the first byte is loaded, so that a stopped download is known too, and again when it is there.
#[cfg_attr(not(test), allow(dead_code))] // Only Auto tune does it.
pub fn add(notes: &Path, download: Download) -> std::io::Result<()> {
    let mut all = read(notes);
    if all.contains(&download) {
        return Ok(());
    }
    all.retain(|other| other.file != download.file);
    all.push(download);
    if let Some(folder) = notes.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let new = notes.with_extension("new");
    std::fs::write(&new, serde_json::to_vec_pretty(&all)?)?;
    std::fs::rename(new, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_is_noted_once() {
        let folder = std::env::temp_dir().join(format!("anvillm-downloads-{}", std::process::id()));
        let notes = folder.join("notes.json");
        let one = |name: &str, bytes| Download { file: folder.join(name), bytes, arrived: true };
        assert!(read(&notes).is_empty());
        for download in [one("a", 1), one("b", 2), one("a", 1), one("a", 3)] {
            add(&notes, download).unwrap();
        }
        assert_eq!(read(&notes), [one("b", 2), one("a", 3)]);
        add(&notes, Download { arrived: false, ..one("a", 3) }).unwrap();
        assert!(!read(&notes)[1].arrived);
        std::fs::write(&notes, r#"[{"file":"old","bytes":4}]"#).unwrap();
        assert!(read(&notes)[0].arrived, "notes of 0.42 and 0.43");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
