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
            about: "The model as a GGUF file. If it is split into several files, choose the first one. Each model keeps its own settings on this page.",
            kind: File,
            default: "",
        },
        Setting {
            name: "ple",
            short: &[],
            old: None,
            title: "PLE file",
            about: "Only needed if the model's PLE table (also called lookup or n-gram table) is in another folder or has a different name. A GGUF file that contains the table, for example from Strata. Empty: AnviLLM looks for it next to the model.",
            kind: File,
            default: "",
        },
        Setting {
            name: "mmproj",
            short: &["-mm"],
            old: Some("pictures"),
            title: "Vision file (mmproj)",
            about: "Lets the model see images. A GGUF file with mmproj in its name, made for the same model.",
            kind: File,
            default: "",
        },
        Setting {
            name: "alias",
            short: &["-a"],
            old: Some("name"),
            title: "Display name",
            about: "Shown in the message box. Empty: the file name.",
            kind: Text,
            default: "",
        },
    ],
};
