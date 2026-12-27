//! The places of the pictures among the tokens of a prompt.

use anyhow::{Context, Result};
use rusting_strata::tokenizer::Tokenizer;
use rusting_strata::vision::{expand_images, Prompt as Layout};

use crate::families::Family;
use crate::pictures::{PictureId, Pictures};

/// The pictures of a prompt, in their order.
pub struct Shown {
    pub ids: Vec<PictureId>,
    /// The tokens with a place for every part of a picture, and their positions.
    pub layout: Layout,
}

/// The tokens that stand for a picture in the text.
pub struct Marks {
    start: u32,
    pad: u32,
    end: u32,
}

impl Marks {
    pub fn of(family: &dyn Family, tokenizer: &Tokenizer) -> Result<Self> {
        let marks = family.picture_marks().context("this model can't look at pictures")?;
        let id = |name: &str| tokenizer.token_id(name).with_context(|| format!("this model has no {name}"));
        Ok(Self { start: id(marks.start)?, pad: id(marks.pad)?, end: id(marks.end)? })
    }

    pub fn picture(&self) -> [u32; 3] {
        [self.start, self.pad, self.end]
    }

    /// The model could have written such a token itself, and then the pictures would be miscounted.
    pub fn without(&self, tokens: &[u32]) -> Vec<u32> {
        tokens.iter().copied().filter(|token| !self.picture().contains(token)).collect()
    }

    /// The finished prompt, and its tokens with the number of each picture in them: a prompt goes
    /// on from another only if it shows the same pictures.
    pub fn lay_out(&self, tokens: &[u32], ids: Vec<PictureId>, pictures: &Pictures) -> Result<(Vec<u32>, Shown)> {
        let grids = ids.iter().map(|&id| pictures.grid(id).context("unknown picture")).collect::<Result<Vec<_>>>()?;
        let layout = expand_images(tokens, self.start, self.end, self.pad, &grids)?;
        Ok((layout.cache_keys(&ids), Shown { ids, layout }))
    }
}
