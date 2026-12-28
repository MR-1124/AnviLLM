//! How each kind of model wants to be talked to. Nothing outside this folder knows a word of a
//! model's chat format.
//!
//! A new kind of model is a folder here with a type that implements [`Family`], and its line in
//! [`ALL`]. `docs/CODE.md` has the steps.

#[cfg(test)]
mod made_up;
pub mod qwen35;
pub mod qwen4;
#[cfg(test)]
mod tests;

use anyhow::{bail, Result};
use rusting_strata::chat::Json;
use rusting_strata::gguf::Gguf;

use crate::prompt::Turn;
use crate::untrusted::Harmless;
use crate::ThinkEffort;

const ALL: &[&dyn Family] = &[&qwen4::Qwen4, &qwen35::Qwen35];

/// What a model file says about itself.
pub struct About<'a> {
    pub architecture: &'a str,
    pub template: Option<&'a str>,
}

/// How a model writes its thoughts, and how they can be ended for it.
pub struct Thoughts {
    pub open: &'static str,
    pub close: &'static str,
    /// Put in when the thoughts have used up most of the answer.
    pub hint: &'static str,
    /// Ends the thoughts when the hint did not help, and the answer goes on.
    pub limit: &'static str,
    /// Ends the thoughts of an answer that was stopped in them.
    pub stopped: &'static str,
}

/// The control tokens around a picture. `pad` stands for each of its parts.
pub struct PictureMarks {
    pub start: &'static str,
    pub pad: &'static str,
    pub end: &'static str,
}

/// Turns what the model writes into the window's form: thoughts in `<think>`, calls as in
/// `src/tools/parse.rs`.
pub trait ForWindow {
    /// What can be shown by now. The beginning of a tag may have to wait.
    fn push(&mut self, piece: &str) -> String;
    /// What was still waiting at the end.
    fn finish(&mut self) -> String;
}

/// The text of a turn must never change later, or the whole chat is read again: old thoughts stay,
/// and each result of a tool is a turn of its own.
pub trait Family: Sync {
    /// Said to the user: "Qwen4".
    fn name(&self) -> &'static str;
    fn knows(&self, about: &About) -> bool;
    /// The thinking levels it has, from the most to the least.
    fn efforts(&self) -> &'static [ThinkEffort];

    /// What stands before every chat.
    fn start_text(&self, system: &str, tools: &[Json], effort: ThinkEffort) -> String;
    /// One finished turn. `turn` is in the window's form, and what others wrote goes through `safe`.
    fn turn(&self, turn: &Turn, safe: &Harmless) -> String;
    /// A user's turn with pictures: what comes before and after them.
    fn around_pictures(&self, turn: &Turn, safe: &Harmless) -> (String, String);
    /// The beginning of an answer, which the model goes on from.
    fn opening(&self, thinking: bool) -> &'static str;
    /// The end of every turn.
    fn end(&self) -> &'static str;
    /// The token that every turn begins with.
    fn begin(&self) -> &'static str;

    /// `None`: it can't think.
    fn thoughts(&self) -> Option<&'static Thoughts>;
    /// The tokens around a call. Repeating is not punished between them.
    fn call_tags(&self) -> Option<(&'static str, &'static str)>;
    /// What it takes for structure, besides its control tokens.
    fn structure(&self) -> &'static [&'static str];
    /// `None`: it can't look at pictures.
    fn picture_marks(&self) -> Option<&'static PictureMarks>;
    /// `None`: it writes like that already.
    fn for_window(&self) -> Option<Box<dyn ForWindow>>;
}

/// The family of a model file, before anything of it is loaded.
pub fn of(file: &Gguf) -> Result<&'static dyn Family> {
    let text = |name: &str| file.meta.get(name).and_then(|value| value.as_str());
    let architecture = text("general.architecture").unwrap_or("unknown");
    find(&About { architecture, template: text("tokenizer.chat_template") })
}

/// The template of a model that only thinks when it is told to asks for exactly that.
pub fn thinks_unasked(file: &Gguf) -> bool {
    let template = file.meta.get("tokenizer.chat_template").and_then(|value| value.as_str());
    !template.is_some_and(|text| text.contains("enable_thinking is true"))
}

fn find(about: &About) -> Result<&'static dyn Family> {
    if let Some(&family) = ALL.iter().find(|family| family.knows(about)) {
        return Ok(family);
    }
    let known: Vec<_> = ALL.iter().map(|family| family.name()).collect();
    bail!(
        "AnviLLM doesn't support this model architecture yet ({}). It supports {}. Choose another model file in the settings",
        about.architecture,
        known.join(", "),
    )
}
