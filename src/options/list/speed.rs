//! How the work is cut into pieces.

use super::super::option::Kind::{Choice, Whole};
use super::super::option::{Group, Setting, Used};

pub const SPEED: Group = Group {
    title: "Speed",
    used: Used::LoadedAgain,
    settings: &[
        Setting {
            name: "run-on",
            short: &[],
            old: None,
            title: "Where the model runs",
            about: "auto takes the graphics card, and the processor for a small model when there is no card for it. processor \
                    is slow and only good for small models.",
            kind: Choice(&["auto", "card", "processor"]),
            default: "auto",
        },
        Setting {
            name: "ubatch-size",
            short: &["-ub"],
            old: Some("micro_batch"),
            title: "Micro-batch",
            about: "Tokens that the graphics card reads at once. More read faster and need more graphics memory.",
            kind: Whole(1, 65_536),
            default: "960",
        },
        Setting {
            name: "batch-size",
            short: &["-b"],
            old: None,
            title: "Batch",
            about: "Most tokens in one call. At least as many as the micro-batch.",
            kind: Whole(1, 65_536),
            default: "2048",
        },
        Setting {
            name: "threads",
            short: &["-t"],
            old: None,
            title: "Processor threads",
            about: "Without a number, one for each core.",
            kind: Whole(1, 512),
            default: "",
        },
        Setting {
            name: "threads-batch",
            short: &["-tb"],
            old: None,
            title: "Processor threads for reading",
            about: "Without a number, as many as above.",
            kind: Whole(1, 512),
            default: "",
        },
        Setting {
            name: "flash-attn",
            short: &["-fa"],
            old: None,
            title: "Flash attention",
            about: "A faster way to calculate with less memory.",
            kind: Choice(&["auto", "on", "off"]),
            default: "auto",
        },
    ],
};
