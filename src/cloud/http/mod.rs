//! One question to a server, answered piece by piece. On Windows its own HTTPS does the work, so
//! the program needs no library for it. Everywhere certificates and proxies are those of the system.

use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::{Arc, Mutex};

use super::address::Address;

#[cfg(not(windows))]
mod plain;
#[cfg(not(windows))]
mod secure;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
use plain::carry_out;
#[cfg(windows)]
use windows::carry_out;

/// Pieces of at most 8 KB that may wait to be read.
const PIECES: usize = 64;

pub struct Ask {
    pub address: Address,
    pub method: &'static str,
    /// What comes after the start of the address.
    pub path: &'static str,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

pub enum Piece {
    /// Comes first.
    Head { status: u16, retry_after: Option<u32> },
    Data(Vec<u8>),
    /// The server has said everything.
    End,
}

/// Why there was no answer at all, or not all of it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Failure {
    /// The name of the server can't be looked up, which mostly means no internet.
    Offline,
    NotReached,
    Slow,
    /// The other side could not prove who it is.
    NotSafe,
    Broken,
    /// With the number that Windows gave.
    #[cfg_attr(not(windows), allow(dead_code))]
    Other(u32),
}

/// A question on its way. Letting go of it closes the connection, and the server stops writing.
pub struct Running {
    pub pieces: Receiver<Result<Piece, Failure>>,
    stop: Stop,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.stop();
    }
}

pub fn start(ask: Ask) -> Running {
    // A server that is faster than the reader has to wait, or its pieces would pile up here.
    let (out, pieces) = sync_channel(PIECES);
    let stop = Stop::default();
    let own = stop.clone();
    let failed = out.clone();
    let thread = std::thread::Builder::new().name("cloud".to_owned()).spawn(move || {
        let result = carry_out(&ask, &own, &mut |piece| out.send(Ok(piece)).is_ok());
        own.stop();
        let _ = out.send(result.map(|()| Piece::End));
    });
    if thread.is_err() {
        let _ = failed.send(Err(Failure::Broken));
    }
    Running { pieces, stop }
}

/// Closes a connection exactly once, from whichever thread is first. A read that waits on it
/// then ends with an error.
#[derive(Clone, Default)]
struct Stop(Arc<Mutex<Closer>>);

#[derive(Default)]
struct Closer {
    stopped: bool,
    close: Option<Box<dyn FnOnce() + Send>>,
}

impl Stop {
    /// Says how to close the connection. Returns false when it is closed already.
    fn closes_with(&self, close: impl FnOnce() + Send + 'static) -> bool {
        let mut closer = self.0.lock().unwrap_or_else(|broken| broken.into_inner());
        if closer.stopped {
            close();
            return false;
        }
        closer.close = Some(Box::new(close));
        true
    }

    fn stop(&self) {
        let mut closer = self.0.lock().unwrap_or_else(|broken| broken.into_inner());
        closer.stopped = true;
        if let Some(close) = closer.close.take() {
            close();
        }
    }
}
