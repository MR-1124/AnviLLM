//! A model that writes everything another way than Qwen4. It shows that the rest of the engine takes
//! a family at its word.

use rusting_strata::chat::{Json, Template};

use super::{About, Family, ForWindow, PictureMarks, Thoughts};
use crate::prompt::{Role, Turn};
use crate::untrusted::Harmless;
use crate::ThinkEffort;

pub struct MadeUp;

const THOUGHTS: Thoughts =
    Thoughts { open: "((", close: "))", hint: " Soon!", limit: "))", stopped: "))" };

/// The window's calls as this model writes them: `[call name {"path": "a"}]`.
fn calls(text: &str) -> String {
    let Some((mut text, calls)) = Template::Xml.parse_calls(text, &[]) else { return text.to_owned() };
    for (name, values) in calls {
        text += &format!("[call {name} {values}]");
    }
    text
}

impl Family for MadeUp {
    fn name(&self) -> &'static str {
        "Made up"
    }

    fn knows(&self, about: &About) -> bool {
        about.architecture == "made-up"
    }

    fn efforts(&self) -> &'static [ThinkEffort] {
        &[ThinkEffort::Low, ThinkEffort::Off]
    }

    fn start_text(&self, system: &str, tools: &[Json], _: ThinkEffort) -> String {
        format!("{system} {} tools.", tools.len())
    }

    fn turn(&self, turn: &Turn, safe: &Harmless) -> String {
        match turn.role {
            Role::User => format!("[you] {}/", safe.foreign(&turn.text)),
            Role::Tool => format!("[result] {}/", safe.foreign(&turn.text)),
            Role::Assistant => format!("[me] (({})){}/", safe.foreign(&turn.thoughts), safe.own(&calls(&turn.text))),
        }
    }

    fn around_pictures(&self, turn: &Turn, safe: &Harmless) -> (String, String) {
        ("[you] ".to_owned(), format!("{}/", safe.foreign(&turn.text)))
    }

    fn opening(&self, thinking: bool) -> &'static str {
        if thinking { "[me] ((" } else { "[me] " }
    }

    fn end(&self) -> &'static str {
        "/"
    }

    fn begin(&self) -> &'static str {
        "["
    }

    fn thoughts(&self) -> Option<&'static Thoughts> {
        Some(&THOUGHTS)
    }

    fn call_tags(&self) -> Option<(&'static str, &'static str)> {
        None
    }

    fn structure(&self) -> &'static [&'static str] {
        &["[you]", "[me]", "[call"]
    }

    fn picture_marks(&self) -> Option<&'static PictureMarks> {
        None
    }

    fn for_window(&self) -> Option<Box<dyn ForWindow>> {
        Some(Box::new(Thinking::default()))
    }
}

/// Only the end of the thoughts: enough to see that a tag in two pieces waits.
#[derive(Default)]
struct Thinking(String);

impl ForWindow for Thinking {
    fn push(&mut self, piece: &str) -> String {
        self.0 += piece;
        let ready = self.0.replace("))", "</think>");
        self.0 = if ready.ends_with(')') { ")".to_owned() } else { String::new() };
        ready[..ready.len() - self.0.len()].to_owned()
    }

    fn finish(&mut self) -> String {
        std::mem::take(&mut self.0)
    }
}
