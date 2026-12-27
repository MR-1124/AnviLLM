//! Qwen4, as its own chat template has it.

mod calls;
mod control_words;
mod format;
mod picture_marks;
mod thinking;

use rusting_strata::chat::{Json, Template};

use super::{About, Family, ForWindow, PictureMarks, Thoughts};
use crate::prompt::Turn;
use crate::untrusted::Harmless;
use crate::ThinkEffort;

pub struct Qwen4;

impl Family for Qwen4 {
    fn name(&self) -> &'static str {
        "Qwen4"
    }

    /// Other models have the same architecture but another template, such as Qwen3.8-Flash-Next.
    fn knows(&self, about: &About) -> bool {
        let template = |text| matches!(Template::detect(Some(text)), Template::Qwen4 { .. });
        about.architecture == "qwen4exp" && about.template.is_none_or(template)
    }

    fn efforts(&self) -> &'static [ThinkEffort] {
        &thinking::EFFORTS
    }

    fn start_text(&self, system: &str, tools: &[Json], effort: ThinkEffort) -> String {
        format::start_text(system, tools, effort)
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
        Some(calls::TAGS)
    }

    fn structure(&self) -> &'static [&'static str] {
        &control_words::STRUCTURE
    }

    fn picture_marks(&self) -> Option<&'static PictureMarks> {
        Some(&picture_marks::MARKS)
    }

    /// The window took its form from Qwen4.
    fn for_window(&self) -> Option<Box<dyn ForWindow>> {
        None
    }
}
