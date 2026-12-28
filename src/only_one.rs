//! Only one window at a time works with the same chats. Two would write over each other's files, and
//! load the model twice.

use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

/// A window that was just closed may still be giving its memory back.
const PATIENCE: Duration = Duration::from_secs(5);
const LOOK: Duration = Duration::from_millis(100);

pub const OPEN_ALREADY: &str = "AnviLLM is already open. You can find it in the taskbar.\n\n\
    A second window with the same chats could overwrite what the first one saves.";

/// Holds the folder until the program ends. The system lets go of it even after a crash.
pub struct Held(Option<File>);

impl Held {
    pub fn nothing() -> Self {
        Self(None)
    }

    /// No other window has the folder open. Without this nobody knows.
    pub fn for_sure(&self) -> bool {
        self.0.is_some()
    }
}

/// `None` when another window works with this folder.
pub fn hold(folder: &Path) -> Option<Held> {
    hold_within(folder, PATIENCE)
}

fn hold_within(folder: &Path, patience: Duration) -> Option<Held> {
    // Where this can't work, a window is better than none. The storage says itself what is wrong.
    let file = std::fs::create_dir_all(folder).and_then(|()| {
        // Not emptied: the other window holds it.
        File::options().write(true).create(true).truncate(false).open(folder.join("window.lock"))
    });
    let Ok(file) = file else {
        return Some(Held(None));
    };
    let started = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Some(Held(Some(file))),
            Err(TryLockError::Error(_)) => return Some(Held(None)),
            Err(TryLockError::WouldBlock) if started.elapsed() >= patience => return None,
            Err(TryLockError::WouldBlock) => std::thread::sleep(LOOK),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_window_waits_and_then_gives_up() {
        let folder = std::env::temp_dir().join(format!("anvillm-one-{}", crate::storage::new_id()));
        let first = hold(&folder).unwrap();
        assert!(hold_within(&folder, Duration::from_millis(150)).is_none());
        let closing = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(first);
        });
        assert!(hold(&folder).is_some(), "the first one was only closing");
        closing.join().unwrap();
        let _ = std::fs::remove_dir_all(folder);
    }
}
