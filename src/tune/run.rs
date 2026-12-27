//! Holds the place of the model while Auto tune is open. The connection lets the model before it
//! end first, so the graphics card is empty when the other program starts.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::engine::{Link, Model};

pub const CLOSED: &str = "Auto tune was closed";
/// `tuner/src/window.rs` reads it.
const FROM_WINDOW: &str = "ANVILLM_TUNE_FROM_WINDOW";
const LOOK: Duration = Duration::from_millis(100);

pub struct Running {
    pub program: PathBuf,
}

impl Model for Running {
    fn name(&self) -> String {
        "Auto tune".to_owned()
    }

    fn run(self: Box<Self>, link: Link) -> Result<(), String> {
        let loading = link.loading();
        // Its own flags are the same as here, so settings from the start count there too.
        let mut child = Command::new(&self.program)
            .args(std::env::args_os().skip(1))
            .env(FROM_WINDOW, "1")
            // It closes when this end is gone, so it never stays behind.
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("Auto tune could not be started: {error}"))?;
        while loading(0.0) {
            match child.try_wait() {
                Ok(None) => std::thread::sleep(LOOK),
                Ok(Some(_)) => return Err(CLOSED.to_owned()),
                Err(error) => {
                    end(&mut child);
                    return Err(format!("Auto tune has a problem: {error}"));
                }
            }
        }
        end(&mut child);
        Ok(())
    }
}

/// Nothing is lost: it only saves when it is done.
fn end(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}
