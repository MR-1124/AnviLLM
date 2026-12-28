//! How the next word is chosen, and how many there are.

use super::super::option::Kind::{Part, Whole};
use super::super::option::{Group, Setting, Used};

pub const ANSWERS: Group = Group {
    title: "Generation",
    used: Used::NextAnswer,
    settings: &[
        Setting {
            name: "temp",
            short: &["--temperature"],
            old: None,
            title: "Temperature",
            about: "Higher values give more varied answers. 0 always picks the most likely token.",
            kind: Part(0.0, 5.0),
            default: "0.6",
        },
        Setting {
            name: "top-p",
            short: &[],
            old: None,
            title: "Top P",
            about: "Only considers the most likely tokens that together reach this probability. 1 turns it off.",
            kind: Part(0.0, 1.0),
            default: "0.95",
        },
        Setting {
            name: "top-k",
            short: &[],
            old: None,
            title: "Top K",
            about: "Only considers this many of the most likely tokens. 0 turns it off.",
            kind: Whole(0, 1_000_000),
            default: "40",
        },
        Setting {
            name: "repeat-penalty",
            short: &[],
            old: None,
            title: "Repeat penalty",
            about: "Discourages repeated text. 1 turns it off. High values break tool calls, because those repeat the same characters.",
            kind: Part(1.0, 2.0),
            default: "1.05",
        },
        Setting {
            name: "repeat-last-n",
            short: &[],
            old: None,
            title: "Repeat penalty range",
            about: "How many of the latest tokens the penalty looks at.",
            kind: Whole(0, 65_536),
            default: "64",
        },
        Setting {
            name: "predict",
            short: &["-n", "--n-predict"],
            old: None,
            title: "Max answer length",
            about: "In tokens, including the thinking. -1 uses the rest of the context.",
            kind: Whole(-1, 1_048_576),
            default: "-1",
        },
    ],
};
