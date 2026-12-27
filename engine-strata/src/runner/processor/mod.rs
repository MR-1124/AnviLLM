//! A model on the processor alone, for computers without a graphics card that can be used. Good for small
//! ones.
//!
//! What it knows is one row of tokens. It can go back to a place in it: the attention layers only
//! forget what came later, and the recurrent ones get the state back that was put aside there.

mod marks;
mod saved;
#[cfg(test)]
mod tests;

use std::path::Path;

use anyhow::{ensure, Context, Result};
use rusting_strata::expert_observe::ExpertObserver;
use rusting_strata::model::{Model, State};
use rusting_strata::ops::Sampler;
use rusting_strata::vision::VisionProjector;

use self::marks::Mark;
use super::{Between, Counts, Runner, Seen};
use crate::pictures::Rows;
use crate::prompt::Prompt;

/// Tokens between two looks at the stop button.
const PART: usize = 32;
/// Places to go back to, the start text besides.
const MARKS: usize = 2;

pub struct Processor<'m> {
    model: &'m Model<'m>,
    state: State,
    /// Everything it has taken in, a picture with its number as in `Prompt::tokens`.
    tokens: Vec<u32>,
    /// From the shortest to the longest.
    marks: Vec<Mark>,
    /// How long the start text is. Its mark stays.
    start: usize,
}

impl<'m> Processor<'m> {
    pub fn new(model: &'m Model<'m>) -> Self {
        Self { model, state: State::new(&model.cfg), tokens: Vec::new(), marks: Vec::new(), start: 0 }
    }

    fn forget(&mut self) {
        self.state = State::new(&self.model.cfg);
        self.tokens.clear();
        self.marks.clear();
    }

    /// The best place to go on from for these tokens: all it knows, or a mark. At least one token has to be
    /// left to read.
    fn place(&self, tokens: &[u32]) -> usize {
        let same = self.tokens.iter().zip(tokens).take_while(|(old, new)| old == new).count();
        if same == self.tokens.len() && same < tokens.len() {
            return same;
        }
        let fits = |mark: &&Mark| mark.length <= same && mark.length < tokens.len();
        self.marks.iter().rev().find(fits).map_or(0, |mark| mark.length)
    }

    fn go_back(&mut self, length: usize) -> Result<()> {
        if length == self.tokens.len() {
            return Ok(());
        }
        if length == 0 {
            self.forget();
            return Ok(());
        }
        self.marks.retain(|mark| mark.length <= length);
        let mark = self.marks.last().filter(|mark| mark.length == length).context("no mark there")?;
        mark.give_back(&mut self.state);
        self.tokens.truncate(length);
        Ok(())
    }

    fn put_mark(&mut self) {
        if self.marks.iter().any(|mark| mark.length == self.tokens.len()) {
            return;
        }
        self.marks.push(Mark::of(&self.state));
        let later = self.marks.iter().filter(|mark| mark.length > self.start).count();
        if later > MARKS {
            let start = self.start;
            let oldest = self.marks.iter().position(|mark| mark.length > start);
            oldest.map(|at| self.marks.remove(at));
        }
    }

    /// Goes to the end of `tokens`, with a mark at each of `stops`. `feed` takes in the tokens from here to there.
    fn read_to(
        &mut self,
        tokens: &[u32],
        stops: [usize; 2],
        between: Between,
        mut feed: impl FnMut(&mut Self, usize) -> Result<Vec<f32>>,
    ) -> Result<(Vec<f32>, usize)> {
        ensure!(!tokens.is_empty(), "nothing to read");
        let known = self.place(tokens);
        self.go_back(known)?;
        let mut logits = Vec::new();
        while self.tokens.len() < tokens.len() {
            let at = self.tokens.len();
            between(Some((known, at - known)))?;
            let stop = stops.into_iter().filter(|&stop| stop > at).min().unwrap_or(tokens.len());
            let to = (at + PART).min(stop).min(tokens.len());
            logits = feed(self, to)?;
            self.tokens.extend_from_slice(&tokens[at..to]);
            if stops.contains(&to) {
                self.put_mark();
            }
        }
        Ok((logits, known))
    }

    fn take_in(&mut self, token: u32) -> Vec<f32> {
        self.tokens.push(token);
        self.model.step(&mut self.state, token)
    }
}

impl Runner for Processor<'_> {
    fn read(&mut self, prompt: &Prompt, between: Between) -> Result<(Vec<f32>, usize)> {
        self.start = prompt.start;
        let tokens = &prompt.tokens;
        self.read_to(tokens, [prompt.start, prompt.history], between, |own, to| {
            Ok(own.model.prefill(&mut own.state, &tokens[own.tokens.len()..to], &mut |_| {}))
        })
    }

    fn read_pictures(&mut self, prompt: &Prompt, rows: &[Rows], between: Between) -> Result<(Vec<f32>, usize)> {
        let layout = &prompt.shown()?.layout;
        let (ids, places) = (&layout.ids, &layout.positions);
        self.start = prompt.start;
        let done = self.read_to(&prompt.tokens, [prompt.start, prompt.history], between, |own, to| {
            let mut logits = Vec::new();
            for at in own.tokens.len()..to {
                let shown = layout.images.iter().position(|span| (span.start..span.start + span.n_tokens()).contains(&at));
                let row = match shown {
                    Some(picture) => {
                        let row = rows.get(picture).and_then(|rows| rows.get(at - layout.images[picture].start));
                        row.context("a picture that nobody has looked at")?.clone()
                    }
                    None => own.model.embed(ids[at]),
                };
                logits = own.model.step_embed(&mut own.state, row, places[at], ids[at]);
            }
            Ok(logits)
        })?;
        self.state.rope_pos = [layout.next_position; 4];
        Ok(done)
    }

    fn known(&self, prompt: &Prompt) -> usize {
        self.place(&prompt.tokens)
    }

    fn goes_on(&self, prompt: &Prompt) -> bool {
        self.place(&prompt.tokens) > 0
    }

    /// Guessing ahead costs a processor as much as it saves, so there is none.
    fn step(&mut self, next: u32, _row: usize, _guesses: usize, sampler: &mut Sampler) -> Result<(Vec<u32>, u32, usize)> {
        let logits = self.take_in(next);
        Ok((vec![next], sampler.pick(&logits)? as u32, 0))
    }

    fn force(&mut self, token: u32, _row: &mut usize) -> Result<Vec<f32>> {
        Ok(self.take_in(token))
    }

    /// It has taken in exactly the answer. Only guesses could be left to drop.
    fn keep(&mut self, _fed: &[u32], _row: usize, _drop: usize) -> Result<()> {
        Ok(())
    }

    fn text_again(&mut self) -> Result<()> {
        Ok(())
    }

    fn read_start(&mut self, tokens: &[u32], start: usize, between: Between) -> Result<()> {
        self.start = start;
        let part = &tokens[..start];
        // Another start text makes everything new.
        if self.place(part) == 0 {
            self.forget();
        }
        self.read_to(part, [start, start], between, |own, to| {
            Ok(own.model.prefill(&mut own.state, &part[own.tokens.len()..to], &mut |_| {}))
        })?;
        Ok(())
    }

    fn save(&mut self, file: &Path) -> Result<()> {
        saved::write(file, &self.tokens, &self.state)
    }

    fn restore(&mut self, start: &[u32], file: &Path) -> bool {
        self.forget();
        let Ok(state) = saved::read(file, start, &self.model.cfg) else { return false };
        (self.state, self.start) = (state, start.len());
        self.tokens = start.to_vec();
        self.put_mark();
        true
    }

    fn look(&mut self, _projector: &VisionProjector, _on_card: bool, _grid: (usize, usize), see: &dyn Fn() -> Result<Seen>) -> Result<Seen> {
        see()
    }

    fn drafts(&self) -> (usize, usize) {
        (0, 0)
    }

    fn counts(&self) -> Counts {
        Counts::default()
    }

    fn observer(&mut self) -> Option<&mut ExpertObserver> {
        None
    }

    fn memory(&self) -> String {
        let mib = |bytes: usize| bytes as f64 / 1048576.0;
        let marks = self.marks.iter().map(Mark::bytes).sum();
        format!("chat {:.1} MiB, {} places to go back to {:.1} MiB", mib(marks::bytes(&self.state)), self.marks.len(), mib(marks))
    }

    fn kind(&self) -> &'static str {
        "processor"
    }
}
