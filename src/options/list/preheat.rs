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
        title: "Preload experts",
        about: "Copies the experts that the next layer will probably need to the GPU ahead of time. Faster prefill and decode, with the same answers.",
        kind: Switch,
        default: "true",
    }],
};
