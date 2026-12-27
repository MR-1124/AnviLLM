//! `anvillm-model.json` beside the program. It can be written by hand as well.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::list::all;
use super::Values;

const NAME: &str = "anvillm-model.json";

pub fn place() -> Result<PathBuf, String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    Ok(program.with_file_name(NAME))
}

/// Without a file, nothing is set.
pub fn read(file: &Path) -> Result<Values, String> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Values::new()),
        Err(error) => return Err(format!("Can't read {}: {error}", file.display())),
    };
    understand(&text).map_err(|error| format!("Mistake in {}: {error}", file.display()))
}

pub fn understand(text: &str) -> Result<Values, String> {
    let written: Map<String, Value> =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|error| error.to_string())?;
    let mut values = Values::new();
    for (name, value) in written {
        let setting = all()
            .find(|setting| setting.name == name || setting.old == Some(&name))
            .ok_or_else(|| format!("there is no setting “{name}”"))?;
        setting.accept(&value).map_err(|problem| format!("“{name}” {problem}, not {value}"))?;
        if values.insert(setting.name, value).is_some() {
            return Err(format!("“{name}” is there twice, once with its older name"));
        }
    }
    Ok(values)
}

/// In the order of the list, one on each line.
fn text(values: &Values) -> String {
    let mut text = String::from("{");
    for setting in all() {
        if let Some(value) = values.get(setting.name) {
            let comma = if text.len() > 1 { "," } else { "" };
            let _ = write!(text, "{comma}\n  \"{}\": {value}", setting.name);
        }
    }
    text + "\n}\n"
}

pub fn write(file: &Path, values: &Values) -> Result<(), String> {
    replace(file, &text(values))
}

/// Write beside the old file and swap them, so a crash never leaves half a file.
pub fn replace(file: &Path, text: &str) -> Result<(), String> {
    let new = file.with_extension("new");
    std::fs::write(&new, text)
        .and_then(|()| std::fs::rename(&new, file))
        .map_err(|error| format!("could not be saved in {}: {error}", file.display()))
}
