//! From the chat to the tokens that the model reads.

use anyhow::{Context, Result};
use rusting_strata::chat::{tool_def, Json};
use rusting_strata::tokenizer::Tokenizer;

use crate::families::Family;
use crate::picture_prompt::{Marks, Shown};
use crate::pictures::{PictureId, Pictures};
use crate::untrusted::Harmless;
use crate::ThinkEffort;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    User,
    Assistant,
    Tool,
}

/// The exact answer of this engine: how its turn was opened, and every token of it.
#[derive(Clone, PartialEq, Debug)]
pub struct Exact {
    pub thinking: bool,
    pub tokens: Vec<u32>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Turn {
    pub role: Role,
    pub text: String,
    pub thoughts: String,
    pub exact: Option<Exact>,
    /// Shown before the text.
    pub pictures: Vec<PictureId>,
}

impl Turn {
    pub fn new(role: Role, text: &str) -> Self {
        Self { role, text: text.to_owned(), thoughts: String::new(), exact: None, pictures: Vec::new() }
    }
}

pub struct Prompt {
    pub tokens: Vec<u32>,
    /// Up to here it is the start text that all chats share.
    pub start: usize,
    /// Up to here it is the chat so far, without the header of the new answer.
    pub history: usize,
    /// Only with pictures. Then `tokens` has the number of each picture at its first place.
    pub shown: Option<Shown>,
}

impl Prompt {
    pub(crate) fn shown(&self) -> Result<&Shown> {
        self.shown.as_ref().context("a prompt without pictures")
    }

    /// All tokens as the model gets them.
    pub fn real_tokens(&self) -> &[u32] {
        self.shown.as_ref().map_or(&self.tokens, |shown| &shown.layout.ids)
    }
}

/// The texts of all control tokens, once per model. Only the control tokens are read, not the
/// whole vocabulary's bytes.
fn control_words(tokenizer: &Tokenizer) -> Vec<String> {
    (0..tokenizer.vocab_size() as u32)
        .filter(|&id| tokenizer.is_special(id))
        .filter_map(|id| tokenizer.token_text(id))
        .filter(|piece| piece.starts_with('<') && piece.len() > 2)
        .collect()
}

/// Writes a chat down the way the model's family has it.
pub struct Scribe<'t> {
    family: &'static dyn Family,
    tokenizer: &'t Tokenizer,
    control: Vec<String>,
}

impl<'t> Scribe<'t> {
    pub fn new(family: &'static dyn Family, tokenizer: &'t Tokenizer) -> Self {
        Self { family, tokenizer, control: control_words(tokenizer) }
    }

    #[cfg(test)]
    pub fn control(&self) -> &[String] {
        &self.control
    }

    fn safe(&self) -> Harmless<'_> {
        Harmless { control: &self.control, structure: self.family.structure() }
    }

    pub fn opening(&self, thinking: bool) -> Result<Vec<u32>> {
        self.tokenizer.encode(self.family.opening(thinking))
    }

    pub fn build(&self, start: &[u32], turns: &[Turn], thinking: bool, pictures: &Pictures) -> Result<Prompt> {
        let mut tokens = start.to_vec();
        let ids: Vec<_> = turns.iter().flat_map(|turn| turn.pictures.iter().copied()).collect();
        let marks = (!ids.is_empty()).then(|| Marks::of(self.family, self.tokenizer)).transpose()?;
        for turn in turns {
            tokens.extend(self.turn(turn, marks.as_ref())?);
        }
        let header = self.opening(thinking)?;
        tokens.extend(&header);
        let mut shown = None;
        if let Some(marks) = marks {
            let (keys, places) = marks.lay_out(&tokens, ids, pictures)?;
            (tokens, shown) = (keys, Some(places));
        }
        let history = tokens.len() - header.len();
        Ok(Prompt { tokens, start: start.len(), history, shown })
    }

    /// One finished turn. A picture is three tokens here, and gets its places later.
    fn turn(&self, turn: &Turn, marks: Option<&Marks>) -> Result<Vec<u32>> {
        if let Some(exact) = &turn.exact {
            // The text could be cut into other tokens than the model wrote, and then all of it
            // would have to be read again.
            let mut tokens = self.opening(exact.thinking)?;
            match marks {
                Some(marks) => tokens.extend(marks.without(&exact.tokens)),
                None => tokens.extend(&exact.tokens),
            }
            tokens.extend(self.tokenizer.encode(self.family.end())?);
            return Ok(tokens);
        }
        let Some(marks) = marks.filter(|_| !turn.pictures.is_empty()) else {
            return self.tokenizer.encode(&self.family.turn(turn, &self.safe()));
        };
        // The text around a picture is cut into tokens apart from it.
        let (before, after) = self.family.around_pictures(turn, &self.safe());
        let mut tokens = self.tokenizer.encode(&before)?;
        tokens.extend(turn.pictures.iter().flat_map(|_| marks.picture()));
        tokens.extend(self.tokenizer.encode(&after)?);
        Ok(tokens)
    }

    /// How much of the context a turn takes, with its pictures.
    pub fn size(&self, turn: &Turn, pictures: &Pictures) -> Result<usize> {
        let marks = (!turn.pictures.is_empty()).then(|| Marks::of(self.family, self.tokenizer)).transpose()?;
        let places: usize = turn.pictures.iter().map(|&id| pictures.tokens(id).saturating_sub(1)).sum();
        Ok(self.turn(turn, marks.as_ref())?.len() + places)
    }
}

/// The start text: effort, tools and system prompt.
pub fn start_text(family: &dyn Family, system: &str, tools_json: &str, effort: ThinkEffort) -> Result<String> {
    let tools: Vec<Json> = match tools_json {
        "" => Vec::new(),
        list => serde_json::from_str(list).context("the list of tools")?,
    };
    let tools = tools.iter().map(tool_def).collect::<Result<Vec<_>>>()?;
    Ok(family.start_text(system, &tools, effort))
}
