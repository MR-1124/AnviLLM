//! Every model keeps its own settings. `anvillm-model.json` has those of the model in use. When
//! another file is chosen, they go to `anvillm-other-models.json`, and those of the new model come
//! from there.

use std::path::Path;

use serde_json::{Map, Value};

use super::{beside_model, file, Values};

const NAME: &str = "anvillm-other-models.json";

/// These are about the computer, so a model that is new here starts with them.
const COMPUTER: [&str; 2] = ["threads", "threads-batch"];
/// And this is the same for every model, also for one that has settings of its own.
const EVERY_MODEL: &str = "power";

/// One file, however its path is written: a path in the settings may start in the folder of `beside`.
fn key(model: &str, beside: &Path) -> String {
    let slashes = |text: &str| text.trim().replace('\\', "/").to_lowercase();
    let mut path = slashes(model);
    if !path.starts_with('/') && path.as_bytes().get(1) != Some(&b':') {
        path = format!("{}/{path}", slashes(&beside.with_file_name("").to_string_lossy()));
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => _ = parts.pop(),
            part => parts.push(part),
        }
    }
    let root = if path.starts_with('/') { "/" } else { "" };
    format!("{root}{}", parts.join("/"))
}

fn model(values: &Values, beside: &Path) -> Option<String> {
    values.get("model").and_then(Value::as_str).map(|model| key(model, beside))
}

fn read(place: &Path) -> Result<Map<String, Value>, String> {
    let text = match std::fs::read_to_string(place) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(error) => return Err(format!("could not be saved: {} can't be read: {error}", place.display())),
    };
    serde_json::from_str(&text).map_err(|error| format!("could not be saved: error in {}: {error}", place.display()))
}

/// A model that is new here gets the file for pictures that lies beside it.
fn with_eyes(mut values: Values, beside: &Path) -> Values {
    let model = values.get("model").and_then(Value::as_str).map(|model| beside.with_file_name("").join(model));
    if !values.contains_key("mmproj") {
        if let Some(file) = model.and_then(|model| beside_model::file_for_pictures(&model)) {
            values.insert("mmproj", file.to_string_lossy().into());
        }
    }
    values
}

/// The settings to go on with when the model in `new` takes the place of the one in `old`, or when there
/// is none any more. Those of `old` are written down first, so nothing is lost if the program ends in
/// between.
pub fn change(old: &Values, new: &Values, beside: &Path) -> Result<Values, String> {
    let (before, after) = (model(old, beside), model(new, beside));
    if before == after {
        return Ok(new.clone());
    }
    let place = beside.with_file_name(NAME);
    let mut others = read(&place)?;
    let known = after.and_then(|after| others.iter().find(|(name, _)| key(name, beside) == after));
    let known = known.map(|(_, values)| file::understand(&values.to_string())).transpose();
    let known = known.map_err(|error| format!("could not be saved: error in {}: {error}", place.display()))?;
    let same_power = |mut values: Values| {
        values.remove(EVERY_MODEL);
        values.extend(old.get(EVERY_MODEL).map(|value| (EVERY_MODEL, value.clone())));
        values
    };
    let Some(before) = before else {
        // What was set before there was a model is for the first one, unless that has its own.
        let mut values = known.unwrap_or_else(|| with_eyes(new.clone(), beside));
        values.insert("model", new["model"].clone());
        return Ok(same_power(values));
    };
    let computer = || old.iter().filter(|(name, _)| COMPUTER.contains(name)).map(|(&name, value)| (name, value.clone())).collect();
    let is_new = known.is_none();
    let mut values: Values = known.unwrap_or_else(computer);
    if let Some(model) = new.get("model") {
        values.insert("model", model.clone());
    }
    if is_new {
        values = with_eyes(values, beside);
    }

    let old = old.iter().map(|(&name, value)| (name.to_owned(), value.clone())).collect();
    others.retain(|name, _| key(name, beside) != before);
    others.insert(before, Value::Object(old));
    let text = serde_json::to_string_pretty(&others).map_err(|error| error.to_string())?;
    file::replace(&place, &(text + "\n"))?;
    Ok(same_power(values))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file dialog always gives the whole path, and the settings file may have a short one.
    #[test]
    fn another_way_to_write_the_path_is_the_same_model() {
        let beside = std::env::temp_dir().join("anvillm-same-model").join("anvillm-model.json");
        let old = file::understand(r#"{"model": "models\\Qwen.gguf", "mmproj": "eyes.gguf", "temp": 0.3}"#).unwrap();
        let whole = beside.with_file_name("models").join("Qwen.gguf").to_string_lossy().into_owned();
        for path in [whole.clone(), "./models/qwen.gguf".to_owned(), "x/../models/Qwen.gguf".to_owned()] {
            let mut new = old.clone();
            new.insert("model", path.as_str().into());
            assert_eq!(change(&old, &new, &beside).unwrap(), new, "{path}");
        }
        assert_eq!(key(&key(&whole, &beside), &beside), key(&whole, &beside), "a key stays the same");
    }

    #[test]
    fn a_new_model_gets_its_file_for_pictures() {
        let folder = std::env::temp_dir().join(format!("anvillm-eyes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["Qwen4-35B-Q4_K_M.gguf", "Qwen4-35B-Q6_K.gguf", "mmproj-BF16.gguf"] {
            std::fs::write(folder.join(name), "").unwrap();
        }
        let path = |name: &str| Value::from(folder.join(name).to_string_lossy());
        let beside = folder.join("anvillm-model.json");
        let choose = |old: &Values, name: &str| change(old, &Values::from([("model", path(name))]), &beside).unwrap();
        let first = choose(&Values::new(), "Qwen4-35B-Q4_K_M.gguf");
        assert_eq!(first["mmproj"], path("mmproj-BF16.gguf"));
        let second = choose(&first, "Qwen4-35B-Q6_K.gguf");
        assert_eq!(second["mmproj"], path("mmproj-BF16.gguf"));
        // Who has taken it out doesn't get it back.
        let mut without = second.clone();
        without.remove("mmproj");
        let first = choose(&without, "Qwen4-35B-Q4_K_M.gguf");
        assert!(!choose(&first, "Qwen4-35B-Q6_K.gguf").contains_key("mmproj"));
        std::fs::remove_dir_all(folder).unwrap();
    }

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

        let with = |values: &Values, power: &str| {
            let mut values = values.clone();
            values.insert("power", power.into());
            values
        };
        assert_eq!(choose(&with(&other, "eco"), "C:\\Q\\a.gguf"), with(&qwen, "eco"), "Eco stays on with another model");
        assert_eq!(choose(&qwen, "b.gguf"), other, "and off");

        let first = read(r#"{"temp": 0.5}"#);
        assert_eq!(choose(&first, "c.gguf"), read(r#"{"model": "c.gguf", "temp": 0.5}"#), "set before there was a model");

        let mut none = qwen.clone();
        none.remove("model");
        let none = change(&qwen, &none, &beside).unwrap();
        assert_eq!(none, read(r#"{"threads": 8}"#), "taken away, and the next one doesn't get its settings");
        assert_eq!(choose(&none, "d.gguf"), read(r#"{"model": "d.gguf", "threads": 8}"#));
        assert_eq!(choose(&none, "C:\\Q\\a.gguf"), qwen);
        assert_eq!(choose(&with(&none, "eco"), "C:\\Q\\a.gguf"), with(&qwen, "eco"));

        std::fs::write(beside.with_file_name(NAME), "{").unwrap();
        let mut new = qwen.clone();
        new.insert("model", "b.gguf".into());
        assert!(change(&qwen, &new, &beside).unwrap_err().contains("error in"), "nothing is written over");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
