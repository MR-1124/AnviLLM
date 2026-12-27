//! Keeps the computer from going to sleep in the middle of a long download. The screen may go dark.

#[cfg(windows)]
pub struct Awake(());

/// systemd keeps it awake as long as this program of its own runs. Without systemd, nothing does.
#[cfg(not(windows))]
pub struct Awake(Option<std::process::Child>);

#[cfg(windows)]
impl Awake {
    /// For the thread that calls it, until it is dropped there.
    pub fn new() -> Self {
        set(true);
        Self(())
    }
}

#[cfg(windows)]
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
impl Awake {
    pub fn new() -> Self {
        // `cat` ends when its input does, so also when Auto tune is gone all of a sudden.
        let inhibit = std::process::Command::new("systemd-inhibit")
            .args(["--what=idle:sleep", "--who=AnviLLM", "--why=Downloading a model", "cat"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        Self(inhibit.ok())
    }
}

#[cfg(not(windows))]
impl Drop for Awake {
    fn drop(&mut self) {
        if let Some(mut inhibit) = self.0.take() {
            drop(inhibit.stdin.take());
            let _ = inhibit.wait();
        }
    }
}
