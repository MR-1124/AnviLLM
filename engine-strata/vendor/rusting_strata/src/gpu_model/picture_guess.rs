//! Guessing ahead in chats with pictures. Added by AnviLLM.
//!
//! The draft head reads the rows of a picture like those of text: each entry pairs the row's input with the hidden
//! state before it. So it stays in step, and nothing of it has to be set aside. A head that is a little wrong about
//! a picture only guesses worse: every guess is still checked by the model.

use super::*;

/// On with `STRATA_PICTURE_GUESS=1`. Otherwise an image prompt sets the drafters aside, as before.
fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("STRATA_PICTURE_GUESS").is_ok_and(|v| v == "1"))
}

impl<'a> GpuModel<'a> {
    /// Whether the draft head stays during an image prompt. Only the plain MTP head of a model in one part does.
    pub(super) fn head_sees_pictures(&self) -> bool {
        on() && self.next.is_none() && self.slots() == 1 && self.dflash.is_none() && self.ext_draft.is_none()
            && self.mtp.as_ref().is_some_and(|h| h.eagle.is_none())
    }

    /// Whether an image prompt has to set a drafter aside, which also makes the saved states of no use for it.
    pub(super) fn head_blocks_pictures(&self) -> bool {
        let t = self.tail();
        (t.mtp.is_some() || t.dflash.is_some()) && !self.head_sees_pictures()
    }

    /// Before one picture row runs by itself (`step_embed`): the head's entry for it, from the hidden state before.
    pub(super) fn head_before_picture_row(&mut self, id: u32) -> anyhow::Result<()> {
        if self.head_sees_pictures() && self.pos > 0 && self.mtp_synced() {
            let before = self.row_ptr(0);
            self.mtp_run(&[id], before, false)?;
        }
        Ok(())
    }

    /// After a picture the rotary positions are no longer the rows (`rope_offset`). The head then turns its own rows,
    /// as its part of the prompt was read, and not those of the model's last step.
    pub(super) fn head_positions(&self, first: usize, count: usize) -> anyhow::Result<()> {
        if self.rope_offset == 0 { return Ok(()); }
        let rows: Vec<i32> = (first..first + count).flat_map(|at| [at as i32 + self.rope_offset, 0]).collect();
        self.gpu.put(&rows, &self.rope_buf, 0)
    }

    /// The inputs of a chunk's rows for the head: of a picture what the model itself gets, not its placeholder.
    pub(super) fn head_inputs(&self, tokens: &[u32], inputs: &[f32], skip: usize) -> Vec<f32> {
        let c = &self.m.cfg;
        if self.pf_mrope.is_none() { return tokens[skip..].iter().flat_map(|&token| self.m.embed(token)).collect(); }
        inputs.chunks(c.hc_n.max(1) * c.n_embd).skip(skip).flat_map(|row| &row[..c.n_embd]).copied().collect()
    }
}
