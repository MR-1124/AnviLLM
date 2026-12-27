//! Qwen3.5 and Qwen3.6 in all their sizes, as their own chat template has it. Ternary Bonsai 2 is
//! made from them and talks the same way.

mod control_words;
mod format;
mod picture_marks;
#[cfg(test)]
mod tests;
mod thinking;

use rusting_strata::chat::{Json, Template};

use super::{About, Family, ForWindow, PictureMarks, Thoughts};
use crate::prompt::Turn;
use crate::untrusted::Harmless;
use crate::ThinkEffort;

pub struct Qwen35;

/// The same signs around a call as the window has.
const CALL_TAGS: (&str, &str) = ("<tool_call>", "</tool_call>");

impl Family for Qwen35 {
    fn name(&self) -> &'static str {
        "Qwen3.5"
    }

    /// `Template::detect` takes everything that it doesn't know for this one, so the signs are looked for too.
    fn knows(&self, about: &About) -> bool {
        let signs = ["<think>", "<function=", "<tool_response>"];
        let template = |text: &str| {
            matches!(Template::detect(Some(text)), Template::Xml) && signs.iter().all(|sign| text.contains(sign))
        };
        matches!(about.architecture, "qwen35" | "qwen35moe") && about.template.is_some_and(template)
    }

    fn efforts(&self) -> &'static [ThinkEffort] {
        &thinking::EFFORTS
    }

    fn start_text(&self, system: &str, tools: &[Json], _: ThinkEffort) -> String {
        format::start_text(system, tools)
    }

    fn turn(&self, turn: &Turn, safe: &Harmless) -> String {
        format::turn(turn, safe)
    }

    fn around_pictures(&self, turn: &Turn, safe: &Harmless) -> (String, String) {
        format::around_pictures(turn, safe)
    }

    fn opening(&self, thinking: bool) -> &'static str {
        format::opening(thinking)
    }

    fn end(&self) -> &'static str {
        format::END
    }

    fn begin(&self) -> &'static str {
        format::BEGIN
    }

    fn thoughts(&self) -> Option<&'static Thoughts> {
        Some(&thinking::THOUGHTS)
    }

    fn call_tags(&self) -> Option<(&'static str, &'static str)> {
        Some(CALL_TAGS)
    }

    fn structure(&self) -> &'static [&'static str] {
        &control_words::STRUCTURE
    }

    fn picture_marks(&self) -> Option<&'static PictureMarks> {
        Some(&picture_marks::MARKS)
    }

    /// It writes thoughts and calls as the window has them.
    fn for_window(&self) -> Option<Box<dyn ForWindow>> {
        None
    }
}
