//! `--help`: all flags, for whoever starts the program from a terminal. `--licenses`: every license as one text.

use std::fmt::Write as _;

use super::option::{Kind, Setting};
use super::GROUPS;

/// Returns true when that was all the user wanted.
pub fn show_if_asked(licenses: fn() -> String) -> bool {
    let wanted = std::env::args().skip(1).find_map(|argument| match argument.as_str() {
        "--help" | "-h" => Some(text()),
        "--licenses" => Some(licenses()),
        _ => None,
    });
    let Some(wanted) = wanted else {
        return false;
    };
    #[cfg(windows)]
    reach_terminal();
    // Someone may have closed the other end.
    let _ = std::io::Write::write_all(&mut std::io::stdout(), wanted.as_bytes());
    true
}

/// A window program has no terminal by itself, but the one it was started from can be used.
#[cfg(windows)]
fn reach_terminal() {
    use windows_sys::Win32::System::Console::{AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE};
    // SAFETY: neither call has any conditions.
    unsafe {
        // With `> file` or `| more` the text already has a place to go.
        if GetStdHandle(STD_OUTPUT_HANDLE).is_null() {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

pub fn text() -> String {
    let mut text = format!(
        "\nAnviLLM {}\n\n\
         The flags are llama.cpp's. The same names work in anvillm-model.json,\n\
         for example \"ctx-size\": 16384. A flag wins over the file, and the file over the default.\n",
        env!("CARGO_PKG_VERSION")
    );
    for group in GROUPS {
        let _ = writeln!(text, "\n{}", group.title);
        for setting in group.settings {
            let _ = write!(text, "{}", lines(setting));
        }
    }
    text += "\nWindow\n  --simulated\n        Scripted replies, without a model.\n  -h, --help\n        This text.\n  --licenses\n        The licenses of all components.\n\n";
    text
}

fn lines(setting: &Setting) -> String {
    let long = setting.flag();
    let (few, others): (Vec<&str>, Vec<&str>) = setting.short.iter().partition(|flag| !flag.starts_with("--"));
    let mut flags = [few, vec![long.as_str()], others].concat().join(", ");
    match setting.kind {
        Kind::Switch => flags += &format!(", --no-{}", setting.name),
        Kind::File => flags += " FILE",
        Kind::Text => flags += " TEXT",
        Kind::Whole(..) | Kind::Part(..) => flags += " N",
        Kind::Choice(all) => flags += &format!(" {}", all.join("|")),
    }
    let default = match (setting.kind, setting.default) {
        (_, "") => String::new(),
        (Kind::Switch, value) => format!(" (default: {})", if value == "true" { "on" } else { "off" }),
        (_, value) => format!(" (default: {value})"),
    };
    let about = format!("{}{}", setting.about, super::here::note_here(setting));
    format!("  {flags}\n        {about}{default}\n")
}
