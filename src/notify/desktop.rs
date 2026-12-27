//! A notification of a Linux desktop, by `notify-send`. Without that program there is none, and the
//! window still asks for attention in the taskbar.

use std::process::{Command, Stdio};

pub fn show(title: &str, text: &str) {
    // Some desktops read the text as markup.
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    let mut command = Command::new("notify-send");
    command.args(["--app-name=AnviLLM", "--", title, &text]);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // It has to be waited for, or it stays in the list of programs.
    std::thread::spawn(move || drop(command.status()));
}
