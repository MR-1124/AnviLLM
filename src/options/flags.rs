//! The settings that were given when the program was started.

use serde_json::Value;

use super::list::all;
use super::option::{Kind, Setting};
use super::Values;

/// Flags of the window itself, and whether a value follows. They are read where they are used.
const OF_WINDOW: [(&str, bool); 6] =
    [("--simulated", false), ("--help", false), ("-h", false), ("--state", true), ("--chats", true), ("--report", true)];

pub fn given() -> Result<Values, String> {
    // Test programs have flags of their own.
    if cfg!(test) {
        return Ok(Values::new());
    }
    read(std::env::args().skip(1))
}

pub fn read(mut arguments: impl Iterator<Item = String>) -> Result<Values, String> {
    let mut values = Values::new();
    while let Some(argument) = arguments.next() {
        if let Some((_, more)) = OF_WINDOW.iter().find(|(flag, _)| *flag == argument) {
            if *more {
                arguments.next();
            }
            continue;
        }
        let (flag, joined) = match argument.split_once('=') {
            Some((flag, value)) if flag.starts_with('-') => (flag, Some(value.to_owned())),
            _ => (argument.as_str(), None),
        };
        let Some((setting, on)) = find(flag) else {
            return Err(format!("AnviLLM was started with {flag}, which it doesn't know. --help shows all flags."));
        };
        let value = match (setting.kind, joined) {
            (Kind::Switch, None) => Value::from(on),
            (_, joined) => {
                let written = joined.or_else(|| arguments.next()).unwrap_or_default();
                setting.read(&written).map_err(|problem| match written.as_str() {
                    "" => format!("{flag} {problem}"),
                    written => format!("{flag} {problem}, not “{written}”"),
                })?
            }
        };
        values.insert(setting.name, from_here(setting, value));
    }
    Ok(values)
}

/// The setting of a flag, and `false` for one that turns it off.
fn find(flag: &str) -> Option<(&'static Setting, bool)> {
    let exact = all().find(|setting| setting.flag() == flag || setting.short.contains(&flag));
    let off = || {
        let name = flag.strip_prefix("--no-")?;
        all().find(|setting| setting.kind == Kind::Switch && setting.name == name)
    };
    exact.map(|setting| (setting, true)).or_else(|| off().map(|setting| (setting, false)))
}

/// A path after a flag starts in the folder in which the program was started.
fn from_here(setting: &Setting, value: Value) -> Value {
    match (setting.kind, value.as_str().map(std::path::absolute)) {
        (Kind::File, Some(Ok(path))) => Value::from(path.to_string_lossy()),
        _ => value,
    }
}
