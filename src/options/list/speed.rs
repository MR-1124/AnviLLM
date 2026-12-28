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
            title: "Run on",
            about: "auto uses the GPU, or the CPU for a small model if there is no suitable GPU. card is the GPU. processor is the CPU, which is slow and only suits small models.",
            kind: Choice(&["auto", "card", "processor"]),
            default: "auto",
        },
        Setting {
            name: "ubatch-size",
            short: &["-ub"],
            old: Some("micro_batch"),
            title: "Micro-batch size",
            about: "How many prompt tokens the GPU processes at once. More makes prefill faster but needs more VRAM.",
            kind: Whole(1, 65_536),
            default: "960",
        },
        Setting {
            name: "batch-size",
            short: &["-b"],
            old: None,
            title: "Batch size",
            about: "The most prompt tokens per call. At least the micro-batch size.",
            kind: Whole(1, 65_536),
            default: "2048",
        },
        Setting {
            name: "threads",
            short: &["-t"],
            old: None,
            title: "CPU threads",
            about: "How many CPU threads the model uses. Empty: automatic.",
            kind: Whole(1, 512),
            default: "",
        },
        Setting {
            name: "threads-batch",
            short: &["-tb"],
            old: None,
            title: "CPU threads for prefill",
            about: "Empty: the same number as above.",
            kind: Whole(1, 512),
            default: "",
        },
        Setting {
            name: "flash-attn",
            short: &["-fa"],
            old: None,
            title: "Flash attention",
            about: "A faster way to compute attention that also needs less memory.",
            kind: Choice(&["auto", "on", "off"]),
            default: "auto",
        },
    ],
};
