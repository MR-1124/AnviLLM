//! Bold, italic and code inside a line. A sign that has no partner is part of the text: `5*3`,
//! `*.tmp` and `**kwargs` stay as they were written.

use super::{Kind, Parsed, Style};
use crate::formulas::{self, Found};

pub(super) fn inline(kind: Kind, source: &str, writing: bool) -> Parsed {
    let mut text = String::with_capacity(source.len());
    let mut spans = Vec::new();
    let mut style = 0u8;
    let mut start = 0;
    let mut rest = source;
    // The backticks around the code that is being read.
    let mut ticks = 0;
    let mut ends = Ends { writing, missing: [false; 2], ticks_missing: 0 };
    while let Some(ch) = rest.chars().next() {
        let in_code = style & Style::CODE != 0;
        if !in_code && rest.starts_with("\\$") {
            text.push('$');
            rest = &rest[2..];
            continue;
        }
        let before = source[..source.len() - rest.len()].chars().next_back();
        if !in_code && matches!(ch, '$' | '\\') {
            match formulas::at_start(rest, before, writing) {
                Found::Formula(formula, length) => {
                    text.push_str(&formula);
                    rest = &rest[length..];
                    continue;
                }
                Found::Begun => break,
                Found::No => {}
            }
        }
        let run = run(rest, ch);
        let (flag, length, styles) = match ch {
            '`' if in_code => (Style::CODE, run, run == ticks),
            '`' => {
                ticks = run;
                (Style::CODE, run, ends.code(&rest[run..], run))
            }
            '*' if !in_code => {
                let (flag, length) = if run >= 2 { (Style::BOLD, 2) } else { (Style::ITALIC, 1) };
                let after = &rest[length..];
                let styles = match style & flag != 0 {
                    true => !before.is_none_or(char::is_whitespace),
                    false => opens(before, after, writing) && ends.stars(after, length),
                };
                (flag, length, styles)
            }
            _ => (0, ch.len_utf8(), false),
        };
        if !styles {
            text.push_str(&rest[..length]);
            rest = &rest[length..];
            continue;
        }
        if style != 0 && start < text.len() {
            spans.push((start..text.len(), Style(style)));
        }
        start = text.len();
        style ^= flag;
        rest = &rest[length..];
    }
    if style != 0 && start < text.len() {
        spans.push((start..text.len(), Style(style)));
    }
    Parsed { kind, text, spans }
}

/// How often `sign` stands at the start of the text.
fn run(text: &str, sign: char) -> usize {
    text.chars().take_while(|&letter| letter == sign).count()
}

/// Stars can begin something before a word, but not inside one as in `5*3`. Chinese and Japanese
/// have no spaces between words, so there they can.
fn opens(before: Option<char>, after: &str, writing: bool) -> bool {
    let in_word = before.is_some_and(|letter| letter.is_alphanumeric() && letter < '\u{2E80}');
    !in_word && after.chars().next().map_or(writing, |next| !next.is_whitespace())
}

/// Looks for the partner of a sign. Once there is none, no later sign of that kind has one, so a
/// text full of stars is not searched again and again.
struct Ends {
    /// More text may come, so a partner can too.
    writing: bool,
    /// For one star and for two.
    missing: [bool; 2],
    /// A bit for each number of backticks.
    ticks_missing: u64,
}

impl Ends {
    fn code(&mut self, after: &str, ticks: usize) -> bool {
        let bit = 1u64 << ticks.min(63);
        if self.ticks_missing & bit == 0 && code_end(after, ticks).is_none() {
            self.ticks_missing |= bit;
        }
        self.writing || self.ticks_missing & bit == 0
    }

    fn stars(&mut self, after: &str, stars: usize) -> bool {
        let missing = &mut self.missing[stars - 1];
        *missing = *missing || !has_end(after, stars);
        self.writing || !*missing
    }
}

/// Where the code ends that began with so many backticks.
fn code_end(text: &str, ticks: usize) -> Option<usize> {
    let mut at = 0;
    while let Some(found) = text[at..].find('`') {
        at += found;
        let length = run(&text[at..], '`');
        if length == ticks {
            return Some(at);
        }
        at += length;
    }
    None
}

fn has_end(text: &str, stars: usize) -> bool {
    let mut at = 0;
    while let Some(found) = text[at..].find(['*', '`']) {
        let space = text[..at + found].chars().next_back().is_none_or(char::is_whitespace);
        at += found;
        let sign = if text[at..].starts_with('*') { '*' } else { '`' };
        let length = run(&text[at..], sign);
        // Two stars together belong to something bold.
        let fits = if stars == 2 { length >= 2 } else { length % 2 == 1 };
        if sign == '*' && !space && fits {
            return true;
        }
        at += length;
        if sign == '`' {
            at += code_end(&text[at..], length).map_or(0, |end| end + length);
        }
    }
    false
}
