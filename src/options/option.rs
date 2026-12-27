//! One setting: its names, what it means and which values it takes.

use serde_json::Value;

/// The settings that belong together, under one heading.
pub struct Group {
    pub title: &'static str,
    pub used: Used,
    pub settings: &'static [Setting],
}

/// When a change is used.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Used {
    NextAnswer,
    LoadedAgain,
    /// After a new start of the program.
    NewStart,
}

pub struct Setting {
    /// llama.cpp's long flag without the dashes. It is the name in the file as well.
    pub name: &'static str,
    /// Its other flags, with their dashes.
    pub short: &'static [&'static str],
    /// The name in settings files from before there were flags. It still works.
    pub old: Option<&'static str>,
    pub title: &'static str,
    pub about: &'static str,
    pub kind: Kind,
    /// As it is shown. The engine knows its defaults itself, and a test compares them.
    pub default: &'static str,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// A path.
    File,
    Text,
    /// A number without decimals.
    Whole(i64, i64),
    Part(f64, f64),
    Choice(&'static [&'static str]),
    /// As a flag it has no value, and `--no-` in front turns it off.
    Switch,
}

impl Setting {
    pub fn flag(&self) -> String {
        format!("--{}", self.name)
    }

    /// Understand what was written after a flag or into a field.
    pub fn read(&self, written: &str) -> Result<Value, String> {
        let written = written.trim();
        let value = match self.kind {
            Kind::File | Kind::Text | Kind::Choice(_) => Value::from(written),
            Kind::Whole(..) => written.parse::<i64>().map(Value::from).map_err(|_| self.wanted())?,
            Kind::Part(..) => written.replace(',', ".").parse::<f64>().map(Value::from).map_err(|_| self.wanted())?,
            Kind::Switch => written.parse::<bool>().map(Value::from).map_err(|_| self.wanted())?,
        };
        self.accept(&value)?;
        Ok(value)
    }

    pub fn accept(&self, value: &Value) -> Result<(), String> {
        let fits = match self.kind {
            Kind::File | Kind::Text => value.as_str().is_some_and(|text| !text.trim().is_empty()),
            Kind::Whole(least, most) => value.as_i64().is_some_and(|number| (least..=most).contains(&number)),
            Kind::Part(least, most) => value.as_f64().is_some_and(|number| (least..=most).contains(&number)),
            Kind::Choice(all) => value.as_str().is_some_and(|text| all.contains(&text)),
            Kind::Switch => value.is_boolean(),
        };
        if fits { Ok(()) } else { Err(self.wanted()) }
    }

    fn wanted(&self) -> String {
        match self.kind {
            Kind::File => "needs the path of a file".to_owned(),
            Kind::Text => "needs a text".to_owned(),
            Kind::Whole(least, most) => format!("needs a whole number from {least} to {most}"),
            Kind::Part(least, most) => format!("needs a number from {least} to {most}"),
            Kind::Choice(all) => format!("needs one of {}", all.join(", ")),
            Kind::Switch => "needs true or false".to_owned(),
        }
    }
}

/// A value as one would write it.
pub fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}
