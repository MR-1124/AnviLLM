//! Every setting of the model on this computer, one file for each group. A new one is one entry
//! here, and its use in `src/engine/strata/settings.rs`.

mod answers;
mod files;
mod guessing;
mod memory;
mod power;
mod preheat;
mod speed;

use super::option::{Group, Setting};

pub const GROUPS: &[Group] =
    &[files::FILES, power::POWER, memory::MEMORY, answers::ANSWERS, speed::SPEED, preheat::PREHEAT, guessing::GUESSING];

pub fn all() -> impl Iterator<Item = &'static Setting> {
    GROUPS.iter().flat_map(|group| group.settings)
}

pub fn find(name: &str) -> Option<&'static Setting> {
    all().find(|setting| setting.name == name)
}

/// For names that are written in the code.
pub fn named(name: &str) -> &'static Setting {
    find(name).expect("the setting is in the list")
}
