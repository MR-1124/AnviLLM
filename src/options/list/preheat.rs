//! Copying experts before they are needed, with llama.cpp.

use super::super::option::Kind::Switch;
use super::super::option::{Group, Setting, Used};

pub const PREHEAT: Group = Group {
    title: "Preheat",
    // llama.cpp reads it only once.
    used: Used::NewStart,
    settings: &[Setting {
        name: "preheat",
        short: &[],
        old: None,
        title: "Copy experts early",
        about: "The experts that the next layer will probably use are copied to the graphics card ahead of time. Reads and writes faster, with the same answers.",
        kind: Switch,
        default: "true",
    }],
};
