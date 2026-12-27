//! What the engine of this build uses. A setting without a counterpart is hidden in the settings
//! page; the same `anvillm-model.json` is still accepted and keeps working with llama.cpp.

use super::option::Setting;

/// No counterpart in RustingStrata; hidden in its settings page (the file still takes them).
const STRATA_HIDDEN: &[&str] = &[
    "moe-cache-mib", "n-cpu-moe", "n-gpu-layers", "load-mode", "lazy-mode",
    "ubatch-size", "batch-size", "threads-batch",
    "flash-attn", "preheat", "spec-draft-p-min",
];

/// And the other way round: hidden with llama.cpp.
const STRATA_ONLY: &[&str] = &["run-on", "expert-room-mib", "copy-guesses"];

/// Settings that this build's engine has no counterpart for, so they are hidden.
pub fn visible_here(setting: &Setting) -> bool {
    if cfg!(feature = "strata") {
        !STRATA_HIDDEN.contains(&setting.name)
    } else {
        true
    }
}

/// How a setting differs in this engine, for the text under its name. Empty when it is the same.
pub fn note_here(setting: &Setting) -> &'static str {
    if !cfg!(feature = "strata") {
        return "";
    }
    if !visible_here(setting) {
        return " Not used with this engine; kept so the same file works with llama.cpp.";
    }
    match setting.name {
        "cache-type-k" | "cache-type-v" => " With this engine q5_1 becomes q5, and q4_0 and iq4_nl become q4.",
        "threads" => " Without a number this engine uses 6.",
        "expert-room-mib" => " Only for models with experts, like Qwen4 35B-A3B.",
        "spec-type" => " Small models have no part that guesses, so nothing is guessed there. With this engine only draft-mtp and none exist.",
        _ => "",
    }
}
