//! A place in the chat that the model can go back to.

use rusting_strata::model::{LayerState, State};

pub struct Mark {
    /// Tokens before it.
    pub length: usize,
    /// Of the recurrent layers. The others keep what they have and only get shorter.
    layers: Vec<Option<(Vec<f32>, Vec<f32>)>>,
    rope: [i32; 4],
    ple_hist: Vec<f32>,
    ple_prev: [i64; 2],
}

impl Mark {
    pub fn of(state: &State) -> Self {
        let layer = |layer: &LayerState| match layer {
            LayerState::Recurrent { conv, s } => Some((conv.clone(), s.clone())),
            LayerState::Attn { .. } => None,
        };
        Self {
            length: state.pos,
            layers: state.layers.iter().map(layer).collect(),
            rope: state.rope_pos,
            ple_hist: state.ple_hist.clone(),
            ple_prev: state.ple_prev,
        }
    }

    /// `state` must have gone on from here.
    pub fn give_back(&self, state: &mut State) {
        let shorter = |rows: &mut Vec<f32>| rows.truncate(rows.len() / state.pos.max(1) * self.length);
        for (layer, kept) in state.layers.iter_mut().zip(&self.layers) {
            match (layer, kept) {
                (LayerState::Recurrent { conv, s }, Some((old_conv, old_s))) => {
                    conv.clone_from(old_conv);
                    s.clone_from(old_s);
                }
                (LayerState::Attn { k, v, ik }, _) => [k, v, ik].into_iter().for_each(shorter),
                _ => {}
            }
        }
        state.pos = self.length;
        state.rope_pos = self.rope;
        state.ple_hist.clone_from(&self.ple_hist);
        state.ple_prev = self.ple_prev;
    }

    pub fn bytes(&self) -> usize {
        4 * self.layers.iter().flatten().map(|(conv, s)| conv.len() + s.len()).sum::<usize>()
    }
}

/// What the chat itself takes.
pub fn bytes(state: &State) -> usize {
    let layer = |layer: &LayerState| match layer {
        LayerState::Recurrent { conv, s } => conv.len() + s.len(),
        LayerState::Attn { k, v, ik } => k.len() + v.len() + ik.len(),
    };
    4 * state.layers.iter().map(layer).sum::<usize>()
}
