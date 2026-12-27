//! Which model it is.

use super::super::option::Kind::{File, Text};
use super::super::option::{Group, Setting, Used};

pub const FILES: Group = Group {
    title: "Files",
    used: Used::LoadedAgain,
    settings: &[
        Setting {
            name: "model",
            short: &["-m"],
            old: None,
            title: "Model file",
            about: "A GGUF file. Of a model in several files, the first one. Each model keeps its own settings on this page.",
            kind: File,
            default: "",
        },
        Setting {
            name: "mmproj",
            short: &["-mm"],
            old: Some("pictures"),
            title: "File for pictures",
            about: "The part of the model that looks at pictures, a GGUF file with mmproj in its name.",
            kind: File,
            default: "",
        },
        Setting {
            name: "alias",
            short: &["-a"],
            old: Some("name"),
            title: "Name",
            about: "Shown in the message box. Without one, the name of the file is used.",
            kind: Text,
            default: "",
        },
    ],
};
