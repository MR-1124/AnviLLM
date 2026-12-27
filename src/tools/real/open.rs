//! `open_file`: shows a file in the program that the computer itself uses for it. Which one that
//! is, the user has chosen in the system, not here.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

use super::{launch, place};
use crate::tools::opening::opens_later;
use crate::tools::Call;

/// Some systems only answer when the program is closed again. After this long it is open.
const MOST_TIME: Duration = Duration::from_secs(4);

pub fn open(call: &Call, folder: &Path) -> Result<String, String> {
    let path = call.get("path").unwrap_or_default();
    let file = find(folder, path)?;
    if opens_later(path) {
        return Ok(format!("{path} opens on the user's screen as soon as your answer is finished."));
    }
    let (send, answer) = channel();
    std::thread::spawn(move || {
        let _ = send.send(launch::launch(&file));
    });
    match answer.recv_timeout(MOST_TIME) {
        Ok(Ok(())) | Err(RecvTimeoutError::Timeout) => {
            Ok(format!("{path} is open on the user's screen, in their default program."))
        }
        Ok(Err(problem)) => Err(format!("{path} could not be opened: {problem}.")),
        Err(RecvTimeoutError::Disconnected) => Err(format!("{path} could not be opened.")),
    }
}

/// The file as other programs know it. Links are not followed, so what opens is what the user has
/// read in the question or on the button.
pub fn find(folder: &Path, path: &str) -> Result<PathBuf, String> {
    let place = place::find_to_change(folder, path)?;
    match place.path.is_file() {
        true => Ok(place::plain(&place.path)),
        false if place.exists => Err(format!("{path} is a folder. Only files can be opened.")),
        false => Err(format!("There is no {path}.")),
    }
}
