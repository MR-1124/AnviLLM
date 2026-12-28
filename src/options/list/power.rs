//! How hard the computer works. Eco rests between the steps (`engine-strata/src/rest.rs`), so it needs nothing
//! from the other settings: the threads, by hand or from Auto tune, are the same in both.

use super::super::option::Kind::Choice;
use super::super::option::{Group, Setting, Used};

pub const POWER: Group = Group {
    title: "Power",
    used: Used::NextAnswer,
    settings: &[Setting {
        name: "power",
        short: &[],
        old: None,
        title: "Power mode",
        about: "standard runs at full speed. eco takes short breaks while the model works, so the GPU and CPU are busy less of the time. Answers take longer but are just as good. Your other settings, and those from Auto tune, apply in both.",
        kind: Choice(&["eco", "standard"]),
        default: "standard",
    }],
};
