//! Starts the browser without a window, with a profile that is empty and deleted afterwards. It
//! ends together with everything it started.

use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(not(windows))]
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use super::{container::Container, program::Program};
use super::pipe::{self, Ends};
#[cfg(windows)]
use crate::windows_job::{Job, Limits};

const FOLDER: &str = "anvillm-look-";
/// In the profile. `tools/page-check` shows it.
#[cfg(windows)]
pub const ERRORS: &str = "errors.txt";
/// A profile of this age was left behind by a crash.
const OLD: Duration = Duration::from_secs(3600);

/// The usual size of a window on a laptop.
pub const SIZE: (u32, u32) = (1280, 800);

const ALWAYS: &[&str] = &[
    "--headless=new",
    "--remote-debugging-pipe",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-extensions",
    "--disable-sync",
    "--disable-background-networking",
    "--disable-component-update",
    "--disable-breakpad",
    "--mute-audio",
    "--hide-scrollbars",
    "--force-device-scale-factor=1",
    "--disk-cache-size=1",
    // No name is found, and everything else goes to a door that nobody opens. `guard.rs` is the first
    // lock, this is the second.
    "--host-resolver-rules=MAP * ~NOTFOUND",
    "--proxy-server=127.0.0.1:9",
    "--proxy-bypass-list=<-loopback>",
    "--webrtc-ip-handling-policy=disable_non_proxied_udp",
];

/// The browser's own sandbox wants to make rooms of its own, which Windows refuses inside ours, and then
/// the browser ends at once. Ours holds all of its programs: no network, none of the user's files.
#[cfg(windows)]
const LOCKED_IN: &str = "--no-sandbox";

/// 3D is calculated by the processor, because the model fills the graphics card. Windows has its
/// own program part for that (WARP), and elsewhere the browser brings one.
pub const DRAWING: &[&str] = match cfg!(windows) {
    true => &["--use-gl=angle", "--use-angle=d3d11-warp"],
    false => &["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--disable-dev-shm-usage"],
};

/// What the browser may know about its surroundings. Keys and tokens are kept from it.
const ENVIRONMENT: &str = "PATH SystemRoot SystemDrive WINDIR COMSPEC TEMP TMP USERPROFILE HOMEDRIVE HOMEPATH \
    APPDATA LOCALAPPDATA ProgramData ProgramFiles ProgramFiles(x86) ProgramW6432 USERNAME OS \
    NUMBER_OF_PROCESSORS PROCESSOR_ARCHITECTURE HOME LANG XDG_RUNTIME_DIR";

/// Fields are dropped in this order: first the programs end, then their room goes.
pub struct Browser {
    #[cfg(windows)]
    pub program: Option<Program>,
    #[cfg(windows)]
    pub job: Job,
    #[cfg(windows)]
    room: Option<Container>,
    #[cfg(not(windows))]
    child: Child,
    pub profile: PathBuf,
}

impl Browser {
    /// On Windows it is locked in, see `container.rs`.
    pub fn start(program: &Path, more: &[&str]) -> Result<(Self, Ends), String> {
        Self::start_in(program, more, true)
    }

    /// `locked` is only false in `tools/page-check`, to compare.
    #[cfg(windows)]
    pub fn start_in(program: &Path, more: &[&str], locked: bool) -> Result<(Self, Ends), String> {
        let room = if locked { Some(Container::new()?) } else { None };
        let place = match &room {
            Some(room) => room.folder()?,
            None => std::env::temp_dir(),
        };
        tidy(&place);
        let profile = new_folder(&place).map_err(|error| format!("no temporary folder ({error})"))?;
        let job = Job::new(Limits::BROWSER).ok_or("Windows can't hold the browser together")?;
        let mut browser = Self { program: None, job, room, profile };
        let mut command = command(program, more, &browser.profile);
        if browser.room.is_some() {
            command.arg(LOCKED_IN);
        }
        // What it can't say through the pipe. Deleted with the profile.
        let errors = std::fs::File::create(browser.profile.join(ERRORS)).map_err(|error| error.to_string())?;
        let (program, ends) = pipe::spawn(command, &errors, browser.room.as_ref(), &browser.job)?;
        browser.program = Some(program);
        Ok((browser, ends))
    }

    #[cfg(not(windows))]
    pub fn start_in(program: &Path, more: &[&str], _locked: bool) -> Result<(Self, Ends), String> {
        let place = std::env::temp_dir();
        tidy(&place);
        let profile = new_folder(&place).map_err(|error| format!("no temporary folder ({error})"))?;
        match pipe::spawn(command(program, more, &profile)) {
            Ok((child, ends)) => Ok((Self { child, profile }, ends)),
            Err(problem) => {
                let _ = std::fs::remove_dir_all(&profile);
                Err(problem)
            }
        }
    }

    #[cfg(windows)]
    fn end(&mut self) {
        self.job.end();
        self.program = None;
    }

    #[cfg(not(windows))]
    fn end(&mut self) {
        let group = format!("-{}", self.child.id());
        let _ = Command::new("kill").args(["-9", "--", &group]).stderr(Stdio::null()).status();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn command(program: &Path, more: &[&str], profile: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .args(ALWAYS)
        .args(more)
        .arg(format!("--window-size={},{}", SIZE.0, SIZE.1))
        .arg(format!("--user-data-dir={}", profile.display()))
        .env_clear()
        .envs(std::env::vars_os().filter(|(name, _)| known(&name.to_string_lossy())));
    command
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.end();
        // Windows lets go of the files of an ended program a little later.
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.profile).is_ok() || !self.profile.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn known(name: &str) -> bool {
    ENVIRONMENT.split_whitespace().any(|known| known.eq_ignore_ascii_case(name))
}

fn new_folder(place: &Path) -> std::io::Result<PathBuf> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let name = format!("{FOLDER}{time:x}-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
    let folder = place.join(name);
    std::fs::create_dir(&folder).map(|()| folder)
}

/// Profiles that a crash has left behind.
fn tidy(place: &Path) {
    let entries = std::fs::read_dir(place).into_iter().flatten().flatten();
    for entry in entries.filter(|entry| entry.file_name().to_string_lossy().starts_with(FOLDER)) {
        let changed = entry.metadata().and_then(|about| about.modified()).ok();
        if changed.and_then(|changed| changed.elapsed().ok()).is_some_and(|age| age > OLD) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}
