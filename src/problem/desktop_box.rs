//! A message box from the first helper that a Linux desktop has. Without any, the text in the terminal
//! has to do.

use std::process::{Command, Stdio};

fn helpers<'a>(title: &'a str, message: &'a str) -> [(&'static str, Vec<&'a str>); 3] {
    [
        ("zenity", vec!["--info", "--no-markup", "--title", title, "--text", message]),
        ("kdialog", vec!["--title", title, "--msgbox", message]),
        ("xmessage", vec!["-center", message]),
    ]
}

/// Returns when the user has closed it.
pub fn open(title: &str, message: &str) {
    if cfg!(test) {
        return;
    }
    for (program, arguments) in helpers(title, message) {
        let mut command = Command::new(program);
        command.args(arguments).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        // Any end counts: closing the box is not a success for all of them.
        if command.status().is_ok() {
            return;
        }
    }
}
