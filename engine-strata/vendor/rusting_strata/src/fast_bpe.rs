//! A small GPT-2 byte-level BPE tokenizer built directly from the compact GGUF tables, for
//! Qwen4. The `tokenizers` crate keeps the whole vocabulary and merges several times over in the
//! heap (about 55 MiB); this keeps only the token text, a hash table, the byte glyphs and the
//! merge rules sorted by token id pair.

mod merge;
mod split;

use std::sync::Arc;

use anyhow::{Context, Result};

use crate::gguf::Gguf;
use crate::gguf_strings::StringTable;
use crate::tokenizer::gpt2_byte;

const EMPTY: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Rule {
    key: u64,
    rank: u32,
    result: u32,
}

pub struct FastBpe {
    tokens: Arc<StringTable>,
    lookup: Vec<u32>,
    /// Raw byte -> id of its one-character byte-level glyph token.
    glyph: [u32; 256],
    /// Raw byte -> the byte-level glyph character in the token text.
    byte_char: [char; 256],
    rules: Vec<Rule>,
    specials: Vec<(String, u32)>,
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |sum, &b| (sum ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3))
}

fn printable(b: u32) -> bool {
    (33..=126).contains(&b) || (161..=172).contains(&b) || (174..=255).contains(&b)
}

fn byte_chars() -> [char; 256] {
    let mut map = ['\0'; 256];
    let mut next = 256u32;
    for (b, slot) in map.iter_mut().enumerate() {
        if printable(b as u32) {
            *slot = char::from_u32(b as u32).unwrap();
        } else {
            *slot = char::from_u32(next).unwrap();
            next += 1;
        }
    }
    map
}

impl FastBpe {
    pub fn from_gguf(g: &Gguf) -> Result<Option<FastBpe>> {
        let Some(tokens) = g.tables.tokens.clone() else {
            return Ok(None);
        };
        let Some(merges) = g.tables.merges.clone() else {
            return Ok(None);
        };
        let Some(types) = g.tables.types.clone() else {
            return Ok(None);
        };
        let n = tokens.len();
        let size = (n.max(1) * 2).next_power_of_two().max(16);
        let mut lookup = vec![0u32; size];
        let mut glyph = [EMPTY; 256];
        for id in 0..n {
            let text = tokens.get(id).context("token text")?;
            Self::insert(&mut lookup, text, id as u32);
            let mut chars = text.chars();
            if let (Some(c), None) = (chars.next(), chars.next()) {
                if let Some(byte) = gpt2_byte(c) {
                    glyph[byte as usize] = id as u32;
                }
            }
        }
        let mut fast = FastBpe {
            tokens: tokens.clone(),
            lookup,
            glyph,
            byte_char: byte_chars(),
            rules: Vec::with_capacity(merges.len()),
            specials: Vec::new(),
        };
        let mut kept = 0u32;
        let mut joined = String::new();
        for index in 0..merges.len() {
            let Some(line) = merges.get(index) else { continue };
            let Some((a, b)) = line.split_once(' ') else { continue };
            let (Some(ai), Some(bi)) = (fast.lookup(a), fast.lookup(b)) else { continue };
            joined.clear();
            joined.push_str(a);
            joined.push_str(b);
            let Some(result) = fast.lookup(&joined) else { continue };
            fast.rules.push(Rule { key: (u64::from(ai) << 32) | u64::from(bi), rank: kept, result });
            kept += 1;
        }
        fast.rules.sort_by(|a, b| a.key.cmp(&b.key).then(a.rank.cmp(&b.rank)));
        fast.rules.dedup_by_key(|rule| rule.key);
        let specials: Vec<(String, u32)> = (0..n.min(types.len()))
            .filter(|&i| matches!(types[i], 3 | 4))
            .filter_map(|i| tokens.get(i).map(|text| (text.to_owned(), i as u32)))
            .collect();
        fast.specials = specials;
        fast.specials.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
        Ok(Some(fast))
    }

    fn insert(table: &mut [u32], text: &str, id: u32) {
        let mask = table.len() - 1;
        let mut i = (hash(text.as_bytes()) as usize) & mask;
        while table[i] != 0 {
            i = (i + 1) & mask;
        }
        table[i] = id + 1;
    }

    fn lookup(&self, text: &str) -> Option<u32> {
        let mask = self.lookup.len() - 1;
        let mut i = (hash(text.as_bytes()) as usize) & mask;
        for _ in 0..self.lookup.len() {
            let entry = self.lookup[i];
            if entry == 0 {
                return None;
            }
            let id = entry - 1;
            if self.tokens.bytes(id as usize) == Some(text.as_bytes()) {
                return Some(id);
            }
            i = (i + 1) & mask;
        }
        None
    }

    fn rule(&self, a: u32, b: u32) -> Option<(u32, u32)> {
        let key = (u64::from(a) << 32) | u64::from(b);
        self.rules.binary_search_by_key(&key, |rule| rule.key).ok().map(|i| {
            let rule = &self.rules[i];
            (rule.rank, rule.result)
        })
    }

    fn encode_plain(&self, text: &str, out: &mut Vec<u32>) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        for piece in split::split(text) {
            self.encode_piece(piece, out)?;
        }
        Ok(())
    }

    fn encode_piece(&self, piece: &str, out: &mut Vec<u32>) -> Result<()> {
        if piece.is_empty() {
            return Ok(());
        }
        let mut glyph_text = String::with_capacity(piece.len() * 2);
        for &byte in piece.as_bytes() {
            glyph_text.push(self.byte_char[byte as usize]);
        }
        if let Some(id) = self.lookup(&glyph_text) {
            out.push(id);
            return Ok(());
        }
        let mut symbols: Vec<u32> = piece.as_bytes().iter().map(|&byte| self.glyph[byte as usize]).collect();
        if symbols.iter().any(|&id| id == EMPTY) {
            anyhow::bail!("tokenizer: a byte has no glyph token");
        }
        merge::merge(&mut symbols, |a, b| self.rule(a, b));
        out.extend(symbols);
        Ok(())
    }

    pub fn encode(&self, text: &str) -> Result<Vec<u32>> {
        let bytes = text.as_bytes();
        let mut out = Vec::new();
        let (mut start, mut at) = (0usize, 0usize);
        while at < bytes.len() {
            if bytes[at] == b'<' {
                if let Some((special, id)) = self.specials.iter().find(|(text, _)| bytes[at..].starts_with(text.as_bytes())) {
                    if at > start {
                        self.encode_plain(&text[start..at], &mut out)?;
                    }
                    out.push(*id);
                    at += special.len();
                    start = at;
                    continue;
                }
            }
            at += 1;
        }
        if start < bytes.len() {
            self.encode_plain(&text[start..], &mut out)?;
        }
        Ok(out)
    }

    pub fn decode(&self, ids: &[u32], special: &[bool]) -> Result<String> {
        let mut bytes = Vec::new();
        for &id in ids {
            let Some(text) = self.tokens.get(id as usize) else { continue };
            if special.get(id as usize).copied().unwrap_or(false) {
                bytes.extend_from_slice(text.as_bytes());
            } else {
                for c in text.chars() {
                    match gpt2_byte(c) {
                        Some(byte) => bytes.push(byte),
                        None => {
                            let mut buffer = [0u8; 4];
                            bytes.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
                        }
                    }
                }
            }
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    pub fn token_id(&self, text: &str) -> Option<u32> {
        self.lookup(text)
    }

    pub fn vocab_size(&self) -> usize {
        self.tokens.len()
    }

    pub fn token_text(&self, id: u32) -> Option<String> {
        self.tokens.get(id as usize).map(str::to_owned)
    }

    pub fn token_bytes(&self, id: u32, special: bool) -> Vec<u8> {
        let Some(text) = self.tokens.get(id as usize) else { return Vec::new() };
        if special {
            return text.as_bytes().to_vec();
        }
        let mut bytes = Vec::with_capacity(text.len());
        for c in text.chars() {
            match gpt2_byte(c) {
                Some(byte) => bytes.push(byte),
                None => {
                    let mut buffer = [0u8; 4];
                    bytes.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
                }
            }
        }
        bytes
    }
}
