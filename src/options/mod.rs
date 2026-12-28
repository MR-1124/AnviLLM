//! The settings of the model on this computer. Each is described once, in `list/`: startup
//! flags with llama.cpp's own names, `anvillm-model.json` beside the program and the Model page
//! in the settings all go by that list. A flag wins over the file, and the file over the default.

#![allow(dead_code)]

mod beside_model;
mod check;
mod file;
mod flags;
mod help;
pub mod here;
mod list;
mod option;
mod per_model;
mod place;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;

pub use place::place;
pub use help::show_if_asked;
pub use list::{named, GROUPS};
pub use option::{shown, Group, Kind, Setting, Used};

/// Values by the names in the list.
type Values = BTreeMap<&'static str, Value>;

/// What the user has set. Everything else has its default.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    file: Values,
    flags: Values,
}

/// Something is wrong with one setting.
#[derive(Debug, PartialEq)]
pub struct Mistake {
    pub setting: &'static str,
    pub text: String,
}

impl Options {
    /// The flags of this start and the file as it is now.
    pub fn read() -> Result<Self, String> {
        let options = Self { file: file::read(&place()?)?, flags: flags::given()? };
        options.check().map_err(|mistake| format!("{}: {}", named(mistake.setting).flag(), mistake.text))?;
        Ok(options)
    }

    /// Only what the file has, for a start with other words than settings behind the program's name.
    pub fn saved() -> Result<Self, String> {
        Ok(Self { file: file::read(&place()?)?, flags: Values::new() })
    }

    fn check(&self) -> Result<(), Mistake> {
        check::together(self)
    }

    /// What was set, or `None` for the default.
    pub fn get(&self, name: &str) -> Option<&Value> {
        debug_assert!(list::find(name).is_some(), "{name} is not in the list");
        self.flags.get(name).or_else(|| self.file.get(name))
    }

    pub fn whole(&self, name: &str) -> Option<i64> {
        self.get(name)?.as_i64()
    }

    pub fn part(&self, name: &str) -> Option<f32> {
        self.get(name)?.as_f64().map(|value| value as f32)
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        self.get(name)?.as_str()
    }

    pub fn switch(&self, name: &str) -> Option<bool> {
        self.get(name)?.as_bool()
    }

    /// A path in the settings file may start in that file's folder.
    pub fn path(&self, name: &str) -> Option<PathBuf> {
        let path = PathBuf::from(self.text(name)?);
        match place() {
            Ok(file) if !self.by_flag(name) => Some(file.with_file_name("").join(path)),
            _ => Some(path),
        }
    }

    /// What the user calls the model on this computer, or else its file. `None` without a model.
    pub fn model_name(&self) -> Option<String> {
        let file = self.path("model")?;
        let from_file = || file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        Some(self.text("alias").map_or_else(from_file, str::to_owned))
    }

    /// Set at the start of the program, so nothing else can change it now.
    pub fn by_flag(&self, name: &str) -> bool {
        self.flags.contains_key(name)
    }

    pub fn in_file(&self, name: &str) -> bool {
        self.file.contains_key(name)
    }

    #[cfg(test)]
    pub fn set(&mut self, name: &'static str, value: Value) {
        self.file.insert(name, value);
    }

    /// Change one value in the file, or go back to the default with `None`.
    pub fn save(&mut self, setting: &'static Setting, value: Option<Value>) -> Result<(), Mistake> {
        let mistake = |text| Mistake { setting: setting.name, text };
        let mut new = self.clone();
        match value {
            Some(value) => {
                setting.accept(&value).map_err(mistake)?;
                new.file.insert(setting.name, value);
            }
            None => {
                new.file.remove(setting.name);
            }
        }
        let place = place().map_err(mistake)?;
        if setting.name == "model" {
            new.file = per_model::change(&self.file, &new.file, &place).map_err(mistake)?;
        }
        new.check()?;
        file::write(&place, &new.file).map_err(mistake)?;
        *self = new;
        Ok(())
    }

    /// The settings with another value than in `before`, of those that are used at that time.
    pub fn changed(&self, before: &Self, used: Used) -> Vec<&'static Setting> {
        let value = |options: &Self, setting: &Setting| {
            options.get(setting.name).map_or_else(|| setting.default.to_owned(), shown)
        };
        let groups = GROUPS.iter().filter(|group| group.used == used);
        groups.flat_map(|group| group.settings).filter(|setting| value(self, setting) != value(before, setting)).collect()
    }
}
