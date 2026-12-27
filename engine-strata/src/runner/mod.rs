//! Where a model runs: on the graphics card (`card.rs`) or on the processor alone (`processor/`).
//! The rest of the engine only knows this interface.

mod card;
mod choice;
mod processor;

use std::path::Path;
use std::time::Duration;

use anyhow::Result;
use rusting_strata::copy_guess::CopyGuesses;
use rusting_strata::expert_observe::ExpertObserver;
use rusting_strata::ops::Sampler;
use rusting_strata::vision::VisionProjector;

use crate::pictures::Rows;
use crate::prompt::Prompt;

pub(crate) use choice::on_processor;
pub(crate) use processor::Processor;

/// Called between two parts of a prompt with the tokens that were known and those read since, once that is
/// clear. An error ends the reading.
pub type Between<'b> = &'b mut dyn FnMut(Option<(usize, usize)>) -> Result<()>;

/// For the debug lines.
#[derive(Clone, Copy, Default)]
pub struct Counts {
    /// Experts that were on the card, and that were not.
    pub hits: usize,
    pub misses: usize,
    pub swaps: usize,
}

pub trait Runner {
    /// Reads what is new of a prompt: the numbers for the next word, and the tokens that it still knew.
    fn read(&mut self, prompt: &Prompt, between: Between) -> Result<(Vec<f32>, usize)>;
    /// The same with pictures. `rows` is empty for one that [`Self::known`] covers.
    fn read_pictures(&mut self, prompt: &Prompt, rows: &[Rows], between: Between) -> Result<(Vec<f32>, usize)>;
    /// How many tokens of the prompt it would not read again.
    fn known(&self, prompt: &Prompt) -> usize;
    /// Whether it can go on from something it knows, without the saved start text.
    fn goes_on(&self, prompt: &Prompt) -> bool;

    /// Takes in `next`, whose place in the last step is `row`, and chooses the word after it, with at most
    /// `guesses` guessed ahead. Gives the tokens taken in, the one after them, and its row.
    fn step(&mut self, next: u32, row: usize, guesses: usize, sampler: &mut Sampler) -> Result<(Vec<u32>, u32, usize)>;
    /// The same, or a check of tokens copied from the chat where that is expected to be faster. `left`: tokens that
    /// the answer may still take.
    fn copy_step(
        &mut self,
        copies: &mut CopyGuesses,
        next: u32,
        row: usize,
        _left: usize,
        guesses: usize,
        sampler: &mut Sampler,
    ) -> Result<(Vec<u32>, u32, usize)> {
        let step = self.step(next, row, guesses, sampler)?;
        copies.push(&step.0);
        Ok(step)
    }
    /// Takes in a token that it did not choose.
    fn force(&mut self, token: u32, row: &mut usize) -> Result<Vec<f32>>;
    /// Lets the next prompt go on from the answer `fed`, without its last `drop` tokens.
    fn keep(&mut self, fed: &[u32], row: usize, drop: usize) -> Result<()>;

    /// Before the start text is used again after a chat with pictures.
    fn text_again(&mut self) -> Result<()>;
    /// Reads the first `start` of `tokens` so that all chats can go on from there.
    fn read_start(&mut self, tokens: &[u32], start: usize, between: Between) -> Result<()>;
    /// Saves what `read_start` has read.
    fn save(&mut self, file: &Path) -> Result<()>;
    /// `false`: the file does not fit, and it knows nothing now.
    fn restore(&mut self, start: &[u32], file: &Path) -> bool;

    /// Looks at a picture of so many tokens across and down, on the card if `on_card` and there is room.
    fn look(&mut self, projector: &VisionProjector, on_card: bool, grid: (usize, usize), see: &dyn Fn() -> Result<Seen>) -> Result<Seen>;

    /// Guessed, and guessed right, since it was loaded.
    fn drafts(&self) -> (usize, usize);
    fn counts(&self) -> Counts;
    /// The time that experts took on the processor beside the card, for speed tests.
    fn expert_time(&self) -> Duration {
        Duration::ZERO
    }
    /// `None`: nobody can watch its experts.
    fn observer(&mut self) -> Option<&mut ExpertObserver>;
    /// One debug line about its memory.
    fn memory(&self) -> String;
    /// Has a file of its own for the start text: what one kind saves means nothing to the other.
    fn kind(&self) -> &'static str;
    /// Before it is let go.
    fn finish(&mut self) {}
}

/// The parts of a picture as the model gets them, and how many there are across and down.
pub type Seen = (Rows, usize, usize);
