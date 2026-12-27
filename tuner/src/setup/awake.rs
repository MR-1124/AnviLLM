//! Keeps the computer from going to sleep in the middle of a long download. The screen may go dark.

pub struct Awake(());

impl Awake {
    /// For the thread that calls it, until it is dropped there.
    pub fn new() -> Self {
        set(true);
        Self(())
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        set(false);
    }
}

#[cfg(windows)]
fn set(on: bool) {
    use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
    // SAFETY: only a wish to Windows, which ends with this thread at the latest.
    unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
}

#[cfg(not(windows))]
fn set(_on: bool) {}
