//! Compact string tables of the GGUF metadata (`tokenizer.ggml.tokens` and `merges`): one byte
//! arena and offsets instead of hundreds of thousands of `Value::Str` allocations. AnviLLM's
//! step 10: the full metadata took about 37 MiB of private RAM, this about 8 MiB.

use std::sync::Arc;

#[derive(Default)]
pub struct StringTable {
    data: Vec<u8>,
    offsets: Vec<u32>,
}

impl StringTable {
    pub fn push_bytes(&mut self, bytes: &[u8]) {
        if self.offsets.is_empty() {
            self.offsets.push(0);
        }
        self.data.extend_from_slice(bytes);
        self.offsets.push(self.data.len() as u32);
    }

    pub fn len(&self) -> usize {
        self.offsets.len().saturating_sub(1)
    }

    pub fn bytes(&self, index: usize) -> Option<&[u8]> {
        let start = *self.offsets.get(index)? as usize;
        let end = *self.offsets.get(index + 1)? as usize;
        self.data.get(start..end)
    }

    pub fn get(&self, index: usize) -> Option<&str> {
        std::str::from_utf8(self.bytes(index)?).ok()
    }
}

/// The compact tokenizer metadata of a GGUF.
#[derive(Default)]
pub struct StringTables {
    pub tokens: Option<Arc<StringTable>>,
    pub merges: Option<Arc<StringTable>>,
    /// `tokenizer.ggml.token_type`, one byte per token.
    pub types: Option<Vec<u8>>,
}

impl StringTables {
    pub fn table(&self, key: &str) -> Option<&Arc<StringTable>> {
        match key {
            "tokenizer.ggml.tokens" => self.tokens.as_ref(),
            "tokenizer.ggml.merges" => self.merges.as_ref(),
            _ => None,
        }
    }
}

impl crate::gguf::Gguf {
    pub fn strings_len(&self, key: &str) -> Option<usize> {
        if let Some(table) = self.tables.table(key) {
            return Some(table.len());
        }
        self.meta.get(key).and_then(crate::gguf::Value::as_arr).map(|values| values.len())
    }

    pub fn string_at(&self, key: &str, index: usize) -> Option<&str> {
        if let Some(table) = self.tables.table(key) {
            return table.get(index);
        }
        self.meta.get(key).and_then(crate::gguf::Value::as_arr)?.get(index)?.as_str()
    }

    pub fn token_type(&self, index: usize) -> Option<i64> {
        if let Some(types) = &self.tables.types {
            return types.get(index).map(|&value| i64::from(value));
        }
        let value = self.meta.get("tokenizer.ggml.token_type")?.as_arr()?.get(index)?;
        match value {
            crate::gguf::Value::I32(v) => Some(i64::from(*v)),
            _ => value.as_u64().map(|v| v as i64),
        }
    }

    pub fn token_type_count(&self) -> Option<usize> {
        if let Some(types) = &self.tables.types {
            return Some(types.len());
        }
        self.meta.get("tokenizer.ggml.token_type").and_then(crate::gguf::Value::as_arr).map(|a| a.len())
    }

    /// The merge pairs are already in the new tokenizer's rules; only the tokens table is still needed.
    pub fn forget_tokenizer_extras(&mut self) {
        self.tables.merges = None;
        self.tables.types = None;
    }
}
