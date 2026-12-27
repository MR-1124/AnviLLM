//! Follows JSON that arrives in pieces, just enough to know when reading it is worth it.

/// Whether the last piece ended inside a text.
#[derive(Default)]
pub struct Inside {
    text: bool,
    /// The letter before was a backslash.
    escaped: bool,
}

impl Inside {
    /// Take in the next piece. True when a value may have ended in it: a comma or bracket outside of
    /// any text.
    pub fn ends_value(&mut self, piece: &str) -> bool {
        let mut ends = false;
        for byte in piece.bytes() {
            match byte {
                _ if self.escaped => self.escaped = false,
                b'\\' if self.text => self.escaped = true,
                b'"' => self.text = !self.text,
                b',' | b'}' if !self.text => ends = true,
                _ => {}
            }
        }
        ends
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_inside_a_text_end_nothing() {
        let mut inside = Inside::default();
        let pieces = [("{\"a\"", false), (":\"x, } \\", false), ("\", y\\\\", false), ("\"", false), (" ,", true), ("\"b\":[1", false), ("]}", true)];
        for (piece, ends) in pieces {
            assert_eq!(inside.ends_value(piece), ends, "{piece}");
        }
    }
}
