//! What Auto tune has changed in `anvillm-model.json`. It remembers that in a file of its own, so
//! it can put everything back, and never touches a value that the user has written.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::options::{self, named, Options};
use crate::plan::{Choice, Free};

const NAMES: [&str; 3] = ["threads", "spec-type", "spec-draft-n-max"];

fn place() -> Result<PathBuf, String> {
    Ok(options::place()?.with_file_name("anvillm-tune.json"))
}

fn read(file: &Path) -> Map<String, Value> {
    std::fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

/// Set by Auto tune, and not changed since.
fn ours(options: &Options, notes: &Map<String, Value>, name: &str) -> bool {
    options.in_file(name) && !options.by_flag(name) && options.get(name) == notes.get(name)
}

fn is_free(options: &Options, notes: &Map<String, Value>, name: &str) -> bool {
    !options.by_flag(name) && (!options.in_file(name) || ours(options, notes, name))
}

pub fn free(options: &Options) -> Free {
    free_with(options, &place().map(|file| read(&file)).unwrap_or_default())
}

fn free_with(options: &Options, notes: &Map<String, Value>) -> Free {
    let free = |name| is_free(options, notes, name);
    Free { threads: free("threads"), guesses: free("spec-type") && free("spec-draft-n-max") }
}

/// Whether there is something to put back.
pub fn is_tuned() -> bool {
    let (Ok(file), Ok(options)) = (place(), Options::read()) else { return false };
    let notes = read(&file);
    NAMES.iter().any(|name| ours(&options, &notes, name))
}

/// The settings for a choice. `None` is the default.
fn values(choice: Choice) -> [(&'static str, Option<Value>); 3] {
    let guesses = choice.guesses;
    [
        ("threads", Some(choice.threads.into())),
        ("spec-type", (guesses == 0).then(|| "none".into())),
        ("spec-draft-n-max", (guesses > 0).then(|| guesses.into())),
    ]
}

/// Saves only what differs from the settings of now.
pub fn keep(now: Choice, new: Choice) -> Result<(), String> {
    let file = place()?;
    let mut options = Options::read()?;
    let mut notes = read(&file);
    let changes: Vec<_> = values(new)
        .into_iter()
        .filter(|(name, _)| if *name == "threads" { now.threads != new.threads } else { now.guesses != new.guesses })
        .filter(|(name, _)| is_free(&options, &notes, name))
        .collect();
    for (name, value) in &changes {
        match value {
            Some(value) => notes.insert((*name).to_owned(), value.clone()),
            None => notes.remove(*name),
        };
    }
    // The notes come first: with them a half finished change can still be put back.
    write(&file, &notes)?;
    for (name, value) in changes {
        options.save(named(name), value).map_err(|mistake| mistake.text)?;
    }
    Ok(())
}

/// Back to the defaults, except for what the user has set by hand.
pub fn put_back() -> Result<(), String> {
    let file = place()?;
    let mut options = Options::read()?;
    let notes = read(&file);
    for name in NAMES {
        if ours(&options, &notes, name) {
            options.save(named(name), None).map_err(|mistake| mistake.text)?;
        }
    }
    write(&file, &Map::new())
}

fn write(file: &Path, notes: &Map<String, Value>) -> Result<(), String> {
    let text = Value::Object(notes.clone()).to_string();
    std::fs::write(file, text).map_err(|error| format!("The result could not be saved: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_by_hand_are_not_free() {
        let mut options = Options::default();
        let mut notes = Map::new();
        assert_eq!(free_with(&options, &notes), Free { threads: true, guesses: true });
        options.set("threads", 8.into());
        assert!(!free_with(&options, &notes).threads);
        notes.insert("threads".into(), 8.into());
        assert!(free_with(&options, &notes).threads, "Auto tune's own");
        notes.insert("threads".into(), 12.into());
        assert!(!free_with(&options, &notes).threads, "changed by hand since");
        options.set("spec-type", "none".into());
        assert!(!free_with(&options, &notes).guesses);
    }

    #[test]
    fn keeps_only_changes_and_puts_them_back() {
        // Beside the test program, as `Options` has it. The only test that writes there.
        let file = options::place().unwrap();
        std::fs::write(&file, r#"{"temp": 0.3}"#).unwrap();
        let now = Choice { threads: 6, guesses: 1 };
        keep(now, Choice { threads: 12, guesses: 1 }).unwrap();
        let options = Options::read().unwrap();
        assert_eq!((options.whole("threads"), options.in_file("spec-draft-n-max")), (Some(12), false));
        assert!(is_tuned());
        keep(Choice { threads: 12, guesses: 1 }, Choice { threads: 12, guesses: 0 }).unwrap();
        assert_eq!(Options::read().unwrap().text("spec-type"), Some("none"));
        put_back().unwrap();
        let options = Options::read().unwrap();
        assert!(!is_tuned() && !options.in_file("threads") && !options.in_file("spec-type"));
        assert_eq!(options.part("temp"), Some(0.3), "everything else stays");
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_file(place().unwrap()).unwrap();
    }
}
