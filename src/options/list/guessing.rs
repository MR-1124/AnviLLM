//! Guessing the next tokens (MTP).

use super::super::option::Kind::{Choice, Part, Switch, Whole};
use super::super::option::{Group, Setting, Used};

pub const GUESSING: Group = Group {
    title: "Guessing ahead",
    used: Used::LoadedAgain,
    settings: &[
        Setting {
            name: "spec-type",
            short: &[],
            old: None,
            title: "Guess the next tokens",
            about: "draft-mtp lets the model guess and then check itself. Only for models with that part.",
            kind: Choice(&["draft-mtp", "none"]),
            default: "draft-mtp",
        },
        Setting {
            name: "spec-draft-n-max",
            short: &[],
            old: None,
            title: "Tokens to guess",
            about: "At most this many at a time.",
            kind: Whole(1, 16),
            default: "1",
        },
        Setting {
            name: "spec-draft-p-min",
            short: &["--draft-p-min"],
            old: None,
            title: "How sure a guess must be",
            about: "From 0, always guess, to 1.",
            kind: Part(0.0, 1.0),
            default: "0",
        },
        Setting {
            name: "copy-guesses",
            short: &[],
            old: None,
            title: "Guess repeated text",
            about: "When the answer repeats something from the chat, such as a file with a small change, several words are guessed at once. Each guess is checked by the model. It stops by itself where it isn't faster.",
            kind: Switch,
            default: "true",
        },
    ],
};
