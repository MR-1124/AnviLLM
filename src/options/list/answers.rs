//! How the next word is chosen, and how many there are.

use super::super::option::Kind::{Part, Whole};
use super::super::option::{Group, Setting, Used};

pub const ANSWERS: Group = Group {
    title: "Answers",
    used: Used::NextAnswer,
    settings: &[
        Setting {
            name: "temp",
            short: &["--temperature"],
            old: None,
            title: "Temperature",
            about: "Higher is more varied, 0 always takes the most likely word.",
            kind: Part(0.0, 5.0),
            default: "0.6",
        },
        Setting {
            name: "top-p",
            short: &[],
            old: None,
            title: "Top P",
            about: "Leaves out the unlikely words that make up the rest. 1 leaves out none.",
            kind: Part(0.0, 1.0),
            default: "0.95",
        },
        Setting {
            name: "top-k",
            short: &[],
            old: None,
            title: "Top K",
            about: "Only this many of the most likely words. 0 means no limit.",
            kind: Whole(0, 1_000_000),
            default: "40",
        },
        Setting {
            name: "repeat-penalty",
            short: &[],
            old: None,
            title: "Penalty for repeating",
            about: "1 is none. High values break tool calls, which repeat the same signs.",
            kind: Part(1.0, 2.0),
            default: "1.05",
        },
        Setting {
            name: "repeat-last-n",
            short: &[],
            old: None,
            title: "Tokens that count as repeated",
            about: "How far back the penalty looks.",
            kind: Whole(0, 65_536),
            default: "64",
        },
        Setting {
            name: "predict",
            short: &["-n", "--n-predict"],
            old: None,
            title: "Longest answer",
            about: "In tokens, with the thoughts. -1 uses what is left of the context.",
            kind: Whole(-1, 1_048_576),
            default: "-1",
        },
    ],
};
