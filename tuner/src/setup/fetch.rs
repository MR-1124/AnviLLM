//! Brings the files of a model into a folder: first the room on the drive, then file by file,
//! and each one is checked before it gets its real name.

use std::path::{Path, PathBuf};

use super::models::{File, List, Model};
use super::{disk, pieces, whole};
use crate::downloads::{self, Download};
use crate::from_strata::download;

/// Windows needs some room for itself.
const LEFT_FREE: u64 = 5_000_000_000;

pub enum Ended {
    Stopped,
    Problem(String),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Doing {
    Loading,
    /// The connection is broken, and it will try again.
    Waiting,
    Checking,
}

/// Gets what is done, and the bytes of all files that are through with it. Says whether to go on.
pub type Tell<'a> = &'a mut dyn FnMut(Doing, u64) -> bool;

fn part_of(list: &List, file: &File, folder: &Path) -> PathBuf {
    folder.join(download::part_name(&file.save_as, &list.address(file)))
}

fn length(file: &Path) -> Option<u64> {
    std::fs::metadata(file).ok().filter(|found| found.is_file()).map(|found| found.len())
}

/// Bytes that still have to come.
pub fn missing(list: &List, model: &Model, folder: &Path) -> u64 {
    let have = |file: &File| match length(&folder.join(&file.save_as)) {
        Some(_) => file.bytes,
        None => pieces::there(&part_of(list, file, folder), file.bytes, list.piece),
    };
    model.files().map(|file| file.bytes - have(file)).sum()
}

/// Says what is wrong when there is too little room.
pub fn has_room(needed: u64, folder: &Path) -> Result<(), String> {
    match disk::free(folder) {
        Some(free) if needed > 0 && free < needed + LEFT_FREE => Err(format!(
            "There is too little room: {} GB are free there, and {} GB are needed. Free some space or choose a folder on another drive.",
            free / 1_000_000_000,
            (needed + LEFT_FREE).div_ceil(1_000_000_000),
        )),
        _ => Ok(()),
    }
}

pub fn model(list: &List, model: &Model, folder: &Path, tell: Tell) -> Result<(), Ended> {
    std::fs::create_dir_all(folder).map_err(|error| Ended::Problem(format!("{} can't be made: {error}", folder.display())))?;
    has_room(missing(list, model, folder), folder).map_err(Ended::Problem)?;
    let mut before = 0;
    for file in model.files() {
        one(list, file, folder, &mut |doing, done| tell(doing, before + done))?;
        before += file.bytes;
    }
    Ok(())
}

fn one(list: &List, file: &File, folder: &Path, tell: Tell) -> Result<(), Ended> {
    let (place, part) = (folder.join(&file.save_as), part_of(list, file, folder));
    if length(&place).is_some() {
        if check(&place, file, tell)? {
            return Ok(());
        }
        // Perhaps it is the user's own, so it stays.
        return Err(Ended::Problem(format!("Another file with this name is there already: {}. Move it away or choose another folder.", place.display())));
    }
    note(&place, file.bytes);
    pieces::load(&list.address(file), &part, file.bytes, list.piece, tell)?;
    if !check(&part, file, tell)? {
        let gone = pieces::forget(&part).and_then(|()| std::fs::remove_file(&part));
        return Err(Ended::Problem(match gone {
            Ok(()) => "A file arrived damaged and was thrown away. Press Download to load it once more.".to_owned(),
            Err(error) => format!("A file arrived damaged. Delete {} and try again ({error}).", part.display()),
        }));
    }
    std::fs::rename(&part, &place).map_err(|error| Ended::Problem(format!("{} can't be written: {error}", place.display())))?;
    // Only notes, which nobody needs any more.
    let _ = pieces::forget(&part);
    Ok(())
}

/// For uninstalling. Without the note the file only stays then, so a problem here stops nothing.
fn note(place: &Path, bytes: u64) {
    if let Some(notes) = downloads::notes().filter(|_| !cfg!(test)) {
        let _ = downloads::add(&notes, Download { file: place.to_owned(), bytes });
    }
}

fn check(place: &Path, file: &File, tell: Tell) -> Result<bool, Ended> {
    if length(place) != Some(file.bytes) {
        return Ok(false);
    }
    match whole::is_right(place, &file.sha256, &mut |done| tell(Doing::Checking, done)) {
        Ok(Some(right)) => Ok(right),
        Ok(None) => Err(Ended::Stopped),
        Err(error) => Err(Ended::Problem(format!("{} can't be read: {error}", place.display()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::made_up;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("anvillm-fetch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn a_broken_connection_and_a_stop_lose_nothing() {
        let (list, asked) = made_up::serve(made_up::Speed::Full);
        // One in two parts, with pictures.
        let wanted = list.models.iter().find(|model| model.model.len() == 2).unwrap();
        let folder = folder("resume");
        let all = wanted.bytes();
        assert_eq!(missing(&list, wanted, &folder), all);

        let mut stopped_at = 0;
        let ended = model(&list, wanted, &folder, &mut |doing, done| {
            stopped_at = done;
            !(doing == Doing::Loading && done > all / 3)
        });
        assert!(matches!(ended, Err(Ended::Stopped)));
        assert!(missing(&list, wanted, &folder) <= all - all / 3, "what has arrived is kept");

        let (mut least, mut waited) = (u64::MAX, false);
        let ended = model(&list, wanted, &folder, &mut |doing, done| {
            if doing == Doing::Loading {
                least = least.min(done);
            }
            waited |= doing == Doing::Waiting;
            true
        });
        assert!(ended.is_ok());
        assert!(waited, "the made-up site breaks off once for each file");
        assert!(least >= stopped_at, "not from the start again");
        let mut asked = asked.lock().unwrap().clone();
        let all_asked = asked.len();
        asked.sort_unstable();
        asked.dedup();
        assert!(all_asked - asked.len() <= pieces::AT_ONCE, "hardly anything is asked for twice");
        assert_eq!(missing(&list, wanted, &folder), 0);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 3, "no parts are left");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_damaged_file_never_gets_its_name() {
        let (mut list, _) = made_up::serve(made_up::Speed::Full);
        list.models[0].model[0].sha256 = "0".repeat(64);
        let folder = folder("damaged");
        let ended = model(&list, &list.models[0], &folder, &mut |_, _| true);
        assert!(matches!(ended, Err(Ended::Problem(problem)) if problem.contains("damaged")));
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);

        let own = folder.join(&list.models[0].model[0].save_as);
        std::fs::write(&own, "the user's own").unwrap();
        assert!(matches!(model(&list, &list.models[0], &folder, &mut |_, _| true), Err(Ended::Problem(_))));
        assert_eq!(std::fs::read(&own).unwrap(), b"the user's own");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_that_is_gone_ends_it_at_once() {
        let (mut list, _) = made_up::serve(made_up::Speed::Full);
        list.models[0].model[0].path = "gone.gguf".into();
        let folder = folder("gone");
        let ended = model(&list, &list.models[0], &folder, &mut |doing, _| doing != Doing::Waiting);
        assert!(matches!(ended, Err(Ended::Problem(problem)) if problem.contains("404")));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn looks_for_room_first() {
        let here = std::env::temp_dir();
        assert!(has_room(0, &here).is_ok(), "everything is there already");
        assert!(has_room(1 << 60, &here.join("not/made/yet")).unwrap_err().contains("too little room"));
    }
}
