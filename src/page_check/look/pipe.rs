//! The browser is spoken to through two pipes. A port would be open for every program on the
//! computer.

use std::io::{self, PipeReader, PipeWriter};
#[cfg(not(windows))]
use std::process::Child;
use std::process::Command;

#[cfg(windows)]
use std::fs::File;

#[cfg(windows)]
use super::{
    container::Container,
    program::{self, Program},
};
#[cfg(windows)]
use crate::windows_job::Job;

pub struct Ends {
    pub from_browser: PipeReader,
    pub to_browser: PipeWriter,
}

/// The browser hears on its files 3 and 4, and a shell puts the pipes there.
#[cfg(not(windows))]
pub fn spawn(browser: Command) -> Result<(Child, Ends), String> {
    use std::os::unix::process::CommandExt;

    const MOVE: &str = r#"exec 3<&0 4>&1 </dev/null >/dev/null; exec "$0" "$@""#;
    let start = || -> io::Result<(Child, Ends)> {
        let (hears, to_browser) = io::pipe()?;
        let (from_browser, says) = io::pipe()?;
        let mut command = Command::new("/bin/sh");
        command.args(["-c", MOVE]).arg(browser.get_program()).args(browser.get_args());
        command.env_clear().envs(browser.get_envs().filter_map(|(name, value)| Some((name, value?))));
        command.stdin(hears).stdout(says).stderr(std::process::Stdio::null()).process_group(0);
        Ok((command.spawn()?, Ends { from_browser, to_browser }))
    };
    start().map_err(|error| format!("the browser did not start ({error})"))
}

/// The browser gets the numbers of the two handles, first the one it reads from.
#[cfg(windows)]
pub fn spawn(mut browser: Command, errors: &File, room: Option<&Container>, job: &Job) -> Result<(Program, Ends), String> {
    use std::os::windows::io::AsRawHandle;

    let mut start = || -> io::Result<(Program, Ends)> {
        let (hears, to_browser) = io::pipe()?;
        let (from_browser, says) = io::pipe()?;
        let handles = [hears.as_raw_handle(), says.as_raw_handle()];
        let [first, second] = handles.map(|handle| handle as usize);
        browser.arg(format!("--remote-debugging-io-pipes={first},{second}"));
        let program = program::start(&browser, handles.map(|handle| handle.cast()), errors, room, job)?;
        Ok((program, Ends { from_browser, to_browser }))
    };
    start().map_err(|error| format!("the browser did not start ({error})"))
}
