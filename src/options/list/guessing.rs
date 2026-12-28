//! Guessing the next tokens (MTP).

use super::super::option::Kind::{Choice, Part, Switch, Whole};
use super::super::option::{Group, Setting, Used};

pub const GUESSING: Group = Group {
    title: "Speculative decoding",
    used: Used::LoadedAgain,
    settings: &[
        Setting {
            name: "spec-type",
            short: &[],
            old: None,
            title: "Draft method",
            about: "draft-mtp: the model drafts the next tokens with its own MTP layers and then checks them, which is faster. Only for models that have MTP. none turns it off.",
            kind: Choice(&["draft-mtp", "none"]),
            default: "draft-mtp",
        },
        Setting {
            name: "spec-draft-n-max",
            short: &[],
            old: None,
            title: "Max draft tokens",
            about: "The most tokens to draft at a time.",
            kind: Whole(1, 16),
            default: "1",
        },
        Setting {
            name: "spec-draft-p-min",
            short: &["--draft-p-min"],
            old: None,
            title: "Min draft probability",
            about: "How sure the model must be of a drafted token, from 0 (always draft) to 1.",
            kind: Part(0.0, 1.0),
            default: "0",
        },
        Setting {
            name: "copy-guesses",
            short: &[],
            old: None,
            title: "Draft repeated text",
            about: "When the answer repeats text from the chat, such as a file with a small change, several tokens are drafted at once. The model checks each one. It pauses by itself when it isn't faster.",
            kind: Switch,
            default: "true",
        },
    ],
};
