//! Every model keeps its own settings. `anvillm-model.json` has those of the model in use. When
//! another file is chosen, they go to `anvillm-other-models.json`, and those of the new model come
//! from there.

use std::path::Path;

use serde_json::{Map, Value};

use super::{file, Values};

const NAME: &str = "anvillm-other-models.json";

/// These are about the computer, so a model that is new here starts with them.
const COMPUTER: [&str; 2] = ["threads", "threads-batch"];

/// One file, however its path is written.
fn key(model: &str) -> String {
    model.trim().replace('\\', "/").to_lowercase()
}

fn model(values: &Values) -> Option<String> {
    values.get("model").and_then(Value::as_str).map(key)
}

fn read(place: &Path) -> Result<Map<String, Value>, String> {
    let text = match std::fs::read_to_string(place) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(error) => return Err(format!("could not be saved: {} can't be read: {error}", place.display())),
    };
    serde_json::from_str(&text).map_err(|error| format!("could not be saved: mistake in {}: {error}", place.display()))
}

/// The settings to go on with when the model in `new` takes the place of the one in `old`, or when there
/// is none any more. Those of `old` are written down first, so nothing is lost if the program ends in
/// between.
pub fn change(old: &Values, new: &Values, beside: &Path) -> Result<Values, String> {
    let (before, after) = (model(old), model(new));
    if before == after {
        return Ok(new.clone());
    }
    let place = beside.with_file_name(NAME);
    let mut others = read(&place)?;
    let known = after.and_then(|after| others.get(&after)).map(|values| file::understand(&values.to_string())).transpose();
    let known = known.map_err(|error| format!("could not be saved: mistake in {}: {error}", place.display()))?;
    let Some(before) = before else {
        // What was set before there was a model is for the first one, unless that has its own.
        let mut values = known.unwrap_or_else(|| new.clone());
        values.insert("model", new["model"].clone());
        return Ok(values);
    };
    let computer = || old.iter().filter(|(name, _)| COMPUTER.contains(name)).map(|(&name, value)| (name, value.clone())).collect();
    let mut values: Values = known.unwrap_or_else(computer);
    if let Some(model) = new.get("model") {
        values.insert("model", model.clone());
    }

    let old = old.iter().map(|(&name, value)| (name.to_owned(), value.clone())).collect();
    others.insert(before, Value::Object(old));
    let text = serde_json::to_string_pretty(&others).map_err(|error| error.to_string())?;
    file::replace(&place, &(text + "\n"))?;
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_model_gets_its_own_settings_back() {
        let folder = std::env::temp_dir().join(format!("anvillm-per-model-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let beside = folder.join("anvillm-model.json");
        let read = |text: &str| file::understand(text).unwrap();
        let choose = |old: &Values, model: &str| {
            let mut new = old.clone();
            new.insert("model", model.into());
            change(old, &new, &beside).unwrap()
        };
        let qwen = read(r#"{"alias": "Qwen", "model": "C:\\Q\\a.gguf", "mmproj": "eyes.gguf", "temp": 0.3, "threads": 8}"#);
        assert_eq!(choose(&qwen, "c:/q/A.gguf").len(), 5, "the same file");
        assert!(!beside.with_file_name(NAME).exists());

        let mut other = choose(&qwen, "b.gguf");
        assert_eq!(other, read(r#"{"model": "b.gguf", "threads": 8}"#), "no name, pictures or temperature of another model");
        other.insert("temp", 0.9.into());
        assert_eq!(choose(&other, "C:\\Q\\a.gguf"), qwen);
        assert_eq!(choose(&qwen, "b.gguf"), other);

        let first = read(r#"{"temp": 0.5}"#);
        assert_eq!(choose(&first, "c.gguf"), read(r#"{"model": "c.gguf", "temp": 0.5}"#), "set before there was a model");

        let mut none = qwen.clone();
        none.remove("model");
        let none = change(&qwen, &none, &beside).unwrap();
        assert_eq!(none, read(r#"{"threads": 8}"#), "taken away, and the next one doesn't get its settings");
        assert_eq!(choose(&none, "d.gguf"), read(r#"{"model": "d.gguf", "threads": 8}"#));
        assert_eq!(choose(&none, "C:\\Q\\a.gguf"), qwen);

        std::fs::write(beside.with_file_name(NAME), "{").unwrap();
        let mut new = qwen.clone();
        new.insert("model", "b.gguf".into());
        assert!(change(&qwen, &new, &beside).unwrap_err().contains("mistake in"), "nothing is written over");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
