//! A step that checks tokens copied from the chat (`copy_guess`). Added by AnviLLM, taken from RustyStrata
//! (<https://github.com/codename-zen/RustyStrata>, commit fc09c150, `copy_spec_step` and `verify_copied`).
//!
//! Changed here: recurrent layers need no more saved states than the draft head's own guesses do. Each state more
//! takes card memory (about 64 MiB with Qwen's 30 layers), which holds experts instead. A copy that is wrong in
//! the middle goes back to the last saved state and runs its right tokens once more. That time is part of the step, so
//! the choice counts it.

use super::*;
use crate::copy_guess::CopyGuesses;

impl<'a> GpuModel<'a> {
    /// Only the plain MTP head of a model in one part, with one chat at a time.
    fn can_copy(&self) -> bool {
        self.k > 0 && self.next.is_none() && self.rpc.is_empty() && self.slots() == 1 && self.dflash.is_none()
            && self.ext_draft.is_none() && self.mtp.as_ref().is_some_and(|h| h.eagle.is_none())
    }

    /// How many guesses the next `spec_step` asks the draft head for.
    fn head_guesses(&self) -> usize {
        let Some(h) = self.mtp.as_ref() else { return 0 };
        if std::env::var_os("STRATA_MTP_ADAPT").is_some_and(|v| v == "0") { return self.k; }
        if h.adapt_skip > 0 { return 0; }
        let (hits12, hits6) = ((h.adapt_window & 0x0FFF).count_ones(), (h.adapt_window & 0x3F).count_ones());
        let partial = self.cache.as_ref().is_some_and(|c| !c.fully_resident());
        adaptive_draft_len(self.k, hits12, hits6, partial, false)
    }

    /// `spec_step` with a choice in front: that step, or a check of copied tokens where more tokens a second are
    /// expected of it. `left`: tokens the reply may still take.
    pub fn copy_spec_step(&mut self, copies: &mut CopyGuesses, t: u32, row: usize, left: usize, smp: &mut Sampler) -> anyhow::Result<(Vec<u32>, u32, usize)> {
        let clock = std::time::Instant::now();
        if !self.can_copy() {
            let step = self.spec_step(t, row, smp)?;
            copies.push(&step.0);
            return Ok(step);
        }
        let room = self.ctx.saturating_sub(self.pos + 1).min(left.saturating_sub(1)).min(self.tmax() - 1);
        let offer = copies.offer(t, room, self.head_guesses());
        let guessed = self.drafts.0;
        let step = if offer.guess().is_empty() { self.spec_step(t, row, smp)? } else { self.check_copied(t, row, offer.guess(), smp)? };
        copies.observe(&offer, &step.0, step.1, self.drafts.0 - guessed, clock.elapsed().as_secs_f32() * 1e3, row > self.k);
        Ok(step)
    }

    /// Checks `guess` after `t` in one forward and keeps what is right, with the draft head in step.
    pub(super) fn check_copied(&mut self, t: u32, row: usize, guess: &[u32], smp: &mut Sampler) -> anyhow::Result<(Vec<u32>, u32, usize)> {
        // The draft head reads [pend.., t] with the hidden rows of the step before, which the check overwrites.
        let mut first = std::mem::take(&mut self.mtp.as_mut().context("no draft head")?.pend);
        if first.len() != row { first.clear(); }
        first.push(t);
        let rows = self.row_ptr(row + 1 - first.len());
        self.mtp_run(&first, rows, false)?;

        let (start, all) = (self.pos, guess.len());
        let mut toks = vec![t];
        toks.extend_from_slice(guess);
        let (right, next) = if smp.temp <= 0.0 {
            self.verify_greedy(&toks, |best| (0..all).take_while(|&i| best[i] == toks[i + 1]).count())?
        } else {
            self.verify_spec_sampled(&toks, smp)?
        };
        self.drafts.0 += all;
        self.drafts.1 += right;
        toks.truncate(right + 1);
        let mut row = right;
        let mut pend = toks[1..].to_vec();
        if right < all {
            if self.has_delta() && toks.len() > self.nsnap {
                // The tokens after the last saved state run again and overwrite the rows the head still has to read.
                if right > 0 { let rows = self.row_ptr(0); self.mtp_run(&pend, rows, false)?; }
                self.rollback_tokens(start, toks.len(), &toks)?;
                row = toks.len() - self.nsnap - 1;
                pend.clear();
            } else {
                self.rollback(start, toks.len())?;
            }
        }
        let h = self.mtp.as_mut().unwrap();
        h.pend = pend;
        if right > 0 {
            h.adapt_window = ((h.adapt_window << 1) | 1) & 0x0FFF;
            h.adapt_skip = 0;
        }
        Ok((toks, next, row))
    }
}

#[cfg(test)]
mod tests;
