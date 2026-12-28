//! The hidden browser itself: a small Chromium without a window, made by the Chromium project for
//! testing pages. Edge can't be used: it calls Microsoft by itself, and locked in it doesn't answer.
//! It is loaded only when the user presses the button, once, from one fixed address. A new version
//! comes with a new version of AnviLLM, so nothing ever asks for updates in the background.

use std::path::{Path, PathBuf};

#[cfg(windows)]
mod allow;
mod fetch;
#[cfg(test)]
mod tests;
mod unpack;

pub use fetch::{Doing, STOPPED};

/// Exactly one file, so nobody can put another one in its place.
pub struct Source {
    pub version: &'static str,
    pub address: String,
    pub bytes: u64,
    pub sha256: String,
    /// The program in the folder that the file has inside.
    pub program: &'static str,
}

/// Chrome for Testing keeps every version at its address. All of them:
/// https://googlechromelabs.github.io/chrome-for-testing/
pub fn ours() -> Source {
    Source {
        version: "159.0.8154.112",
        address: "https://storage.googleapis.com/chrome-for-testing-public/159.0.8154.112/win64/chrome-headless-shell-win64.zip".to_owned(),
        bytes: 130_120_919,
        sha256: "7ad3b156ffc0c19e6cb6ecb2767c00b4d97496425d1792688e1a98bed58e8ccd".to_owned(),
        program: "chrome-headless-shell.exe",
    }
}

/// Another system has no locked room for it yet, and without one it isn't used.
pub const FITS: bool = cfg!(windows);

#[derive(Clone, PartialEq, Debug)]
pub enum Kept {
    Nothing,
    /// So many bytes have arrived.
    Part(u64),
    /// From before an update of AnviLLM. It still works.
    Older(PathBuf),
    Ready(PathBuf),
}

/// What is in `folder`, which holds nothing else.
pub fn kept(folder: &Path, source: &Source) -> Kept {
    let program = |version: &Path| Some(version.join(source.program)).filter(|program| program.is_file());
    if let Some(ready) = program(&folder.join(source.version)) {
        return Kept::Ready(ready);
    }
    let versions = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    // A folder that isn't finished has another beginning.
    let versions = versions.filter(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(|first: char| first.is_ascii_digit())));
    if let Some(older) = versions.filter_map(|version| program(&version)).max() {
        return Kept::Older(older);
    }
    match std::fs::metadata(folder.join(fetch::part(source))) {
        Ok(part) if part.len() > 0 => Kept::Part(part.len()),
        _ => Kept::Nothing,
    }
}

/// Loads, checks and unpacks it. `tell` says whether to go on; what has arrived is kept for later.
pub fn get(folder: &Path, source: &Source, tell: &mut dyn FnMut(Doing, u64) -> bool) -> Result<(), String> {
    let cant = |error: std::io::Error| format!("{} can't be written ({error})", folder.display());
    std::fs::create_dir_all(folder).map_err(cant)?;
    let part = folder.join(fetch::part(source));
    fetch::load(source, &part, tell)?;
    tell(Doing::Unpacking, 0);
    let fresh = folder.join("unfinished");
    let place = folder.join(source.version);
    let unpacked = clear(&fresh).and_then(|()| unpack::all(&part, &fresh));
    let allowed = unpacked.map_err(cant).and_then(|()| allow(&fresh));
    if let Err(problem) = allowed.and_then(|()| rename(&fresh, &place).map_err(cant)) {
        let _ = clear(&fresh);
        return Err(problem);
    }
    // The new one is there. An old one that is in use goes the next time.
    let _ = std::fs::remove_file(part);
    for old in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()) {
        if old != place {
            let _ = if old.is_dir() { std::fs::remove_dir_all(&old) } else { std::fs::remove_file(&old) };
        }
    }
    Ok(())
}

/// A virus scanner may still be looking at what is new, and then Windows refuses for a moment.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    for _ in 0..50 {
        match std::fs::rename(from, to) {
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {}
            result => return result,
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    std::fs::rename(from, to)
}

/// The user doesn't want it any more.
pub fn remove(folder: &Path) -> Result<(), String> {
    clear(folder).map_err(|error| format!("It can't be removed right now ({error})"))
}

fn clear(folder: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The locked room can read nothing of the user's, so this folder has to be opened to it.
#[cfg(windows)]
fn allow(folder: &Path) -> Result<(), String> {
    allow::reading(folder)
}

#[cfg(not(windows))]
fn allow(_: &Path) -> Result<(), String> {
    Ok(())
}
