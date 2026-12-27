//! The start text in a file, for the next start of the program: its tokens, then the state after them.

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

use anyhow::{ensure, Result};
use rusting_strata::config::ModelConfig;
use rusting_strata::model::{LayerState, State};

const SIGN: &[u8; 8] = b"ANVCPU01";

fn lists(state: &State) -> impl Iterator<Item = &Vec<f32>> {
    state.layers.iter().flat_map(|layer| match layer {
        LayerState::Recurrent { conv, s } => vec![conv, s],
        LayerState::Attn { k, v, ik } => vec![k, v, ik],
    })
}

fn put(out: &mut impl Write, list: &[f32]) -> Result<()> {
    out.write_all(&(list.len() as u64).to_le_bytes())?;
    for part in list.chunks(16_384) {
        out.write_all(&part.iter().flat_map(|number| number.to_le_bytes()).collect::<Vec<_>>())?;
    }
    Ok(())
}

pub fn write(file: &Path, tokens: &[u32], state: &State) -> Result<()> {
    let mut out = BufWriter::new(File::create(file)?);
    out.write_all(SIGN)?;
    out.write_all(&(tokens.len() as u64).to_le_bytes())?;
    for token in tokens {
        out.write_all(&token.to_le_bytes())?;
    }
    for place in state.rope_pos {
        out.write_all(&place.to_le_bytes())?;
    }
    for token in state.ple_prev {
        out.write_all(&token.to_le_bytes())?;
    }
    put(&mut out, &state.ple_hist)?;
    lists(state).try_for_each(|list| put(&mut out, list))?;
    out.flush()?;
    Ok(())
}

struct Source {
    from: BufReader<File>,
    left: u64,
}

impl Source {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut bytes = [0; N];
        self.from.read_exact(&mut bytes)?;
        self.left = self.left.saturating_sub(N as u64);
        Ok(bytes)
    }

    /// `length`: as long as it has to be, if that is fixed.
    fn list(&mut self, length: Option<usize>) -> Result<Vec<f32>> {
        let count = u64::from_le_bytes(self.bytes()?);
        ensure!(count <= self.left / 4 && length.is_none_or(|length| length as u64 == count), "another model's file");
        let mut bytes = vec![0; count as usize * 4];
        self.from.read_exact(&mut bytes)?;
        self.left -= bytes.len() as u64;
        Ok(bytes.chunks_exact(4).map(|four| f32::from_le_bytes([four[0], four[1], four[2], four[3]])).collect())
    }
}

/// Only for exactly these tokens.
pub fn read(file: &Path, tokens: &[u32], model: &ModelConfig) -> Result<State> {
    let file = File::open(file)?;
    let left = file.metadata()?.len();
    let mut source = Source { from: BufReader::new(file), left };
    ensure!(source.bytes::<8>()? == *SIGN, "not a file of the processor");
    ensure!(u64::from_le_bytes(source.bytes()?) == tokens.len() as u64, "another start text");
    for &token in tokens {
        ensure!(u32::from_le_bytes(source.bytes()?) == token, "another start text");
    }
    let mut state = State::new(model);
    for place in &mut state.rope_pos {
        *place = i32::from_le_bytes(source.bytes()?);
    }
    for token in &mut state.ple_prev {
        *token = i64::from_le_bytes(source.bytes()?);
    }
    state.ple_hist = source.list(Some(state.ple_hist.len()))?;
    for layer in &mut state.layers {
        match layer {
            LayerState::Recurrent { conv, s } => {
                *conv = source.list(Some(conv.len()))?;
                *s = source.list(Some(s.len()))?;
            }
            LayerState::Attn { k, v, ik } => {
                for list in [k, v, ik] {
                    *list = source.list(None)?;
                    ensure!(list.len() % tokens.len().max(1) == 0, "another model's file");
                }
            }
        }
    }
    ensure!(source.left == 0, "the file goes on");
    state.pos = tokens.len();
    Ok(state)
}
