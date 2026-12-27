//! Shows that the lock holds, whatever a program tries: this test program starts itself in the
//! locked room and tries to get out. The same outside shows that there was a network at all.

use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::Path;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(3);
/// Cloudflare's name server. Nothing is sent to it but the wish to connect.
const FAR: &str = "1.1.1.1:443";

/// What a program finds. Each line is `name yes` or `name no`.
pub fn run(inside: &str) -> String {
    let near = |address: &str| address.parse::<SocketAddr>().is_ok_and(|address| TcpStream::connect_timeout(&address, WAIT).is_ok());
    let name = ("example.com", 443).to_socket_addrs().is_ok_and(|mut found| found.next().is_some());
    let file = std::env::var("PROBE_FILE").is_ok_and(|file| std::fs::read(file).is_ok());
    let word = |yes| if yes { "yes" } else { "no" };
    format!(
        "far computer {}\nname lookup {}\nUDP {}\nserver on this computer {}\na file of the project {}\nhome {}\n",
        word(near(FAR)), word(name), word(udp_answers()), word(near(inside)), word(file), home()
    )
}

/// Where the browser looks for its usual profile, or Windows' reason for not telling.
#[cfg(windows)]
fn home() -> String {
    use windows_sys::Win32::UI::Shell::{SHGetFolderPathW, CSIDL_LOCAL_APPDATA};
    let mut path = [0_u16; 260];
    // SAFETY: the room has the size that Windows asks for.
    let result = unsafe { SHGetFolderPathW(std::ptr::null_mut(), CSIDL_LOCAL_APPDATA as i32, std::ptr::null_mut(), 0, path.as_mut_ptr()) };
    let path = String::from_utf16_lossy(&path).trim_end_matches('\0').to_owned();
    match (result, path.to_lowercase().contains("pagecheck")) {
        (0, true) => "in the locked room".to_owned(),
        (0, false) => "the user's own".to_owned(),
        _ => format!("not found ({result:#x})"),
    }
}

#[cfg(not(windows))]
fn home() -> &'static str {
    "not on Windows"
}

/// Asks the name server for example.com and waits for its answer, because sending alone proves nothing.
fn udp_answers() -> bool {
    const QUESTION: &[u8] = b"\x12\x34\x01\0\0\x01\0\0\0\0\0\0\x07example\x03com\0\0\x01\0\x01";
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else { return false };
    let _ = socket.set_read_timeout(Some(WAIT));
    socket.send_to(QUESTION, "1.1.1.1:53").is_ok() && socket.recv(&mut [0; 600]).is_ok()
}

/// Whether nothing got out.
#[cfg(windows)]
pub fn check(folder: &Path) -> bool {
    let Ok(server) = TcpListener::bind("127.0.0.1:0") else { return false };
    let here = server.local_addr().map(|here| here.to_string()).unwrap_or_default();
    let secret = folder.join("page.html");
    let _ = std::fs::write(&secret, "secret");
    std::env::set_var("PROBE_FILE", &secret);
    println!("\nThe lock, tried by a program that wants out:");
    let outside = run(&here);
    let inside = match in_locked_room(&here, &secret) {
        Ok(said) => said,
        Err(problem) => {
            println!("  FAIL  {problem}");
            return false;
        }
    };
    for (outside, inside) in outside.lines().zip(inside.lines()) {
        println!("  not locked: {outside:<32} locked: {inside}");
    }
    inside.lines().count() == 6 && inside.lines().take(5).all(|line| line.ends_with(" no"))
}

/// A copy of this program runs there, because it can't read the folder of this one.
#[cfg(windows)]
fn in_locked_room(server: &str, secret: &Path) -> Result<String, String> {
    use crate::page_check::look::{container::Container, program};
    use crate::windows_job::{Job, Limits};
    use std::os::windows::io::AsRawHandle;

    let words = |error: std::io::Error| error.to_string();
    let room = Container::new()?;
    let folder = room.folder()?;
    let (copy, said) = (folder.join("probe.exe"), folder.join("said.txt"));
    let _ = std::fs::remove_file(&said);
    std::fs::copy(std::env::current_exe().map_err(words)?, &copy).map_err(words)?;
    let (reads, writes) = std::io::pipe().map_err(words)?;
    let job = Job::new(Limits::BROWSER).ok_or("no job")?;
    let mut command = std::process::Command::new(&copy);
    command.args(["--probe", server]).arg(&said).env("PROBE_FILE", secret);
    for name in ["SystemRoot", "SystemDrive", "PATH"] {
        command.env(name, std::env::var_os(name).unwrap_or_default());
    }
    // Windows starts nothing in there without this one.
    command.env("LOCALAPPDATA", &folder);
    let errors = std::fs::File::create(folder.join("errors.txt")).map_err(words)?;
    let passed = [reads.as_raw_handle().cast(), writes.as_raw_handle().cast()];
    let running = program::start(&command, passed, &errors, Some(&room), &job).map_err(words)?;
    // Four tries of up to three seconds each.
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(100));
        if let Some(text) = std::fs::read_to_string(&said).ok().filter(|text| text.lines().count() == 6) {
            drop(running);
            std::thread::sleep(Duration::from_millis(200));
            return Ok(text);
        }
    }
    Err("the locked program said nothing".to_owned())
}

#[cfg(not(windows))]
pub fn check(_: &Path) -> bool {
    println!("\nThe lock is only on Windows.");
    let _ = TcpListener::bind("127.0.0.1:0");
    true
}
