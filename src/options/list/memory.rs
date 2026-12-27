//! What takes room in RAM and on the graphics card.

use super::super::option::Kind::{Choice, Switch, Whole};
use super::super::option::{Group, Setting, Used};

const CACHE_TYPES: &[&str] = &["f16", "q8_0", "q5_1", "q4_0", "iq4_nl"];

pub const MEMORY: Group = Group {
    title: "Memory",
    used: Used::LoadedAgain,
    settings: &[
        Setting {
            name: "ctx-size",
            short: &["-c"],
            old: Some("context_tokens"),
            title: "Context",
            about: "Tokens that the model can keep in mind. More need more graphics memory.",
            kind: Whole(4096, 1_048_576),
            default: "32768",
        },
        Setting {
            name: "moe-cache-mib",
            short: &[],
            old: Some("expert_cache_mib"),
            title: "Expert cache",
            about: "Graphics memory in MiB for the experts that are used most. Too much makes everything slower.",
            kind: Whole(0, 1_048_576),
            default: "1792",
        },
        Setting {
            name: "expert-room-mib",
            short: &[],
            old: None,
            title: "Experts' room on the card",
            about: "MiB kept on the graphics card for the experts that are used most. Empty: automatic. A model or context that nobody has measured then gets less than would fit.",
            kind: Whole(512, 1_048_576),
            default: "",
        },
        Setting {
            name: "n-cpu-moe",
            short: &["-ncmoe"],
            old: Some("ram_expert_layers"),
            title: "Layers with experts in RAM",
            about: "Counted from the first one. Fewer are faster and need more graphics memory.",
            kind: Whole(0, 512),
            default: "38",
        },
        Setting {
            name: "n-gpu-layers",
            short: &["-ngl", "--gpu-layers"],
            old: None,
            title: "Layers on the graphics card",
            about: "Without the experts that are kept in RAM. 99 means all.",
            kind: Whole(0, 999),
            default: "99",
        },
        Setting {
            name: "cache-type-k",
            short: &["-ctk"],
            old: None,
            title: "Chat memory, keys",
            about: "How exactly the chat is kept. f16 is the most exact and takes about twice as much as q8_0.",
            kind: Choice(CACHE_TYPES),
            default: "q8_0",
        },
        Setting {
            name: "cache-type-v",
            short: &["-ctv"],
            old: None,
            title: "Chat memory, values",
            about: "The other half of it.",
            kind: Choice(CACHE_TYPES),
            default: "q8_0",
        },
        Setting {
            name: "load-mode",
            short: &["-lm"],
            old: None,
            title: "How the file is loaded",
            about: "mmap reads parts when they are needed, mlock keeps all of it in RAM, none copies it.",
            kind: Choice(&["auto", "none", "mmap", "mlock", "mmap+mlock", "dio"]),
            default: "auto",
        },
        Setting {
            name: "lazy-mode",
            short: &["-lzm"],
            old: None,
            title: "Word table on the SSD",
            about: "Reads its rows when they are needed. off keeps the whole table in RAM, which can be many GB. auto does \
                    it for tables above 4 GB.",
            kind: Choice(&["auto", "on", "off"]),
            default: "auto",
        },
        Setting {
            name: "mmproj-offload",
            short: &[],
            old: Some("pictures_on_card"),
            title: "Look at pictures on the graphics card",
            about: "Off uses the processor, which takes about three times as long.",
            kind: Switch,
            default: "true",
        },
        Setting {
            name: "image-max-tokens",
            short: &[],
            old: None,
            title: "Most tokens for a picture",
            about: "Fewer are faster and show less detail. -1 leaves it to the model.",
            kind: Whole(-1, 65_536),
            default: "-1",
        },
    ],
};
