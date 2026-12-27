//! What to show for a call that the model is still writing. A long file takes minutes, so the
//! line says what is coming and how far it has got.

use super::catalog::{self, RUN_COMMAND};

/// "Writing src/main.rs · 120 lines". `None` for calls that get no line. `coming` counts the lines that
/// are not in `open` yet.
pub fn describe(open: &str, coming: usize) -> Option<String> {
    let name = open.split_once("<function=").and_then(|(_, rest)| rest.split_once('>'));
    let Some((name, rest)) = name else {
        return Some("Preparing a tool".to_owned());
    };
    let tool = catalog::find(name).filter(|tool| tool.name != catalog::REACT)?;
    let mut line = format!("Preparing to {}", tool.wish);
    let start = format!("<parameter={}>", tool.subject);
    let subject = rest.split_once(&start).and_then(|(_, rest)| rest.split_once("</parameter>"));
    if let Some((subject, _)) = subject.filter(|_| tool.name != RUN_COMMAND) {
        // The text of a file is being written now, although it is not on the disk before the end.
        let start = if tool.changes_files { tool.doing.to_owned() } else { line };
        line = format!("{start} {}", subject.trim());
    }
    // Of the value that is being written, without the line of its tag.
    let last = rest.rsplit_once("<parameter=").map(|(_, value)| value).filter(|value| !value.contains("</parameter>"));
    let lines = last.map_or(0, |value| value.lines().skip(1).count()) + coming;
    if tool.changes_files && lines > 10 {
        line = format!("{line} · {lines} lines");
    }
    Some(line)
}
