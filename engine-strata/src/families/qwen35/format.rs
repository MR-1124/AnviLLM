//! How a chat is written down. The start text is RustingStrata's; the turns are put together here,
//! so that exact answers fit in.
//!
//! Two things differ from the template on purpose, because a turn must never change later: old
//! thoughts stay (the template has a switch for that, `preserve_thinking`), and each result of a tool
//! is a turn of its own, also when several come at once.

use rusting_strata::chat::{Json, Msg, Template};

use crate::prompt::{Role, Turn};
use crate::untrusted::Harmless;

pub const BEGIN: &str = "<|im_start|>";
pub const END: &str = "<|im_end|>\n";
const USER: &str = "<|im_start|>user\n";

pub fn opening(thinking: bool) -> &'static str {
    if thinking { "<|im_start|>assistant\n<think>\n" } else { "<|im_start|>assistant\n<think>\n\n</think>\n\n" }
}

/// Tools and system prompt. How long it thinks is not said here.
pub fn start_text(system: &str, tools: &[Json]) -> String {
    Template::Xml.render(&[Msg::new("system", system)], tools, true, true, false)
}

pub fn turn(turn: &Turn, safe: &Harmless) -> String {
    match turn.role {
        Role::User => format!("{USER}{}{END}", safe.foreign(turn.text.trim())),
        Role::Tool => format!("{USER}<tool_response>\n{}\n</tool_response>{END}", safe.foreign(turn.text.trim())),
        Role::Assistant => format!(
            "<|im_start|>assistant\n<think>\n{}\n</think>\n\n{}{END}",
            safe.foreign(turn.thoughts.trim()),
            safe.own(turn.text.trim()),
        ),
    }
}

/// The text comes right behind the pictures.
pub fn around_pictures(turn: &Turn, safe: &Harmless) -> (String, String) {
    (USER.to_owned(), safe.foreign(turn.text.trim()) + END)
}
