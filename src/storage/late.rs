//! Saves a chat on a thread of its own, while an answer goes on. A long chat takes some time to
//! write, and the window would wait for the disk after every round of tools.

use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use super::format::SavedChat;
use super::write;

/// The save that may still be going on. There is never more than one, and everything else that
/// touches the chats waits for it, so an old version can't replace a newer one.
#[derive(Clone, Default)]
pub(super) struct Late(Arc<Mutex<Option<JoinHandle<io::Result<()>>>>>);

impl Late {
    /// How the last one went, once it has ended.
    pub(super) fn wait(&self) -> io::Result<()> {
        let Ok(mut running) = self.0.lock() else {
            return Ok(());
        };
        let ended = running.take().map(JoinHandle::join);
        ended.map_or(Ok(()), |ended| ended.unwrap_or_else(|_| Err(io::Error::other("saving was interrupted"))))
    }

    /// Gives how the one before went.
    pub(super) fn start(&self, file: PathBuf, chat: SavedChat) -> io::Result<()> {
        let before = self.wait();
        let thread = std::thread::Builder::new().spawn(move || write(&file, &chat))?;
        if let Ok(mut running) = self.0.lock() {
            *running = Some(thread);
        }
        before
    }
}
