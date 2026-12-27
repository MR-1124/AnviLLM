//! Colours for the code in answers. The same few rules for every language.

use std::ops::Range;

use super::Style;

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "def", "elif", "else", "enum", "False",
    "false", "fn", "for", "from", "if", "impl", "import", "in", "let", "loop", "match", "mod",
    "move", "mut", "None", "pub", "ref", "return", "self", "static", "struct", "trait", "True",
    "true", "type", "use", "where", "while", "with", "yield",
];

pub fn highlight(code: &str) -> Vec<(Range<usize>, Style)> {
    let bytes = code.as_bytes();
    let mut spans = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let start = at;
        let flag = match bytes[at] {
            b'/' if bytes.get(at + 1) == Some(&b'/') => {
                at += code[at..].find('\n').unwrap_or(code.len() - at);
                Style::COMMENT
            }
            b'#' if bytes.get(at + 1) == Some(&b' ') => {
                at += code[at..].find('\n').unwrap_or(code.len() - at);
                Style::COMMENT
            }
            b'"' => {
                at += 1;
                while at < bytes.len() && bytes[at] != b'"' && bytes[at] != b'\n' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
                at = (at + 1).min(bytes.len());
                while !code.is_char_boundary(at) {
                    at += 1;
                }
                Style::STRING
            }
            byte if byte.is_ascii_digit() => {
                while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || b"._".contains(&bytes[at])) {
                    at += 1;
                }
                Style::NUMBER
            }
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
                    at += 1;
                }
                if KEYWORDS.contains(&&code[start..at]) { Style::KEYWORD } else { 0 }
            }
            _ => {
                at += code[at..].chars().next().map_or(1, char::len_utf8);
                0
            }
        };
        if flag != 0 {
            spans.push((start..at, Style(flag)));
        }
    }
    spans
}
