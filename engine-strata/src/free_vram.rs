//! How much of the graphics card is free, as its driver reports it.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// It usually takes far less than a second. Loading must not wait for it forever.
const PATIENCE: Duration = Duration::from_secs(10);

/// The free video memory in MiB. `None` when the driver doesn't say, or not in time.
pub fn free_vram_mib() -> Option<usize> {
    let mut command = Command::new("nvidia-smi");
    command.args(["--query-gpu=memory.free", "--format=csv,noheader,nounits"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    said(command, PATIENCE)?.lines().next()?.trim().parse().ok()
}

/// What a program prints, a few lines at most. One that takes too long is ended.
fn said(mut command: Command, patience: Duration) -> Option<String> {
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let begin = Instant::now();
    let ended = loop {
        match child.try_wait() {
            Ok(Some(ended)) => break ended,
            Ok(None) if begin.elapsed() < patience => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let mut text = String::new();
    child.stdout.take()?.read_to_string(&mut text).ok()?;
    ended.success().then_some(text)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn shell(script: &str, patience: u64) -> Option<String> {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        said(command, Duration::from_millis(patience))
    }

    #[test]
    fn a_program_that_hangs_is_not_waited_for() {
        assert_eq!(shell("echo 5966", 5_000).as_deref(), Some("5966\n"));
        assert_eq!(shell("echo 5966; exit 1", 5_000), None);
        let begin = Instant::now();
        assert_eq!(shell("exec sleep 20", 100), None);
        assert!(begin.elapsed() < Duration::from_secs(5));
        assert_eq!(said(Command::new("no-such-program-here"), PATIENCE), None);
    }
}
