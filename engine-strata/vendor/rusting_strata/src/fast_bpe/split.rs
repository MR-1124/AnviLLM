//! Added by AnviLLM: cuts text the way `QWEN35_RE` does, without a regex engine. The letters, marks and numbers are
//! those of Unicode's tables; Rust's `is_alphabetic` is another set (it lacks many marks and has some numbers and
//! symbols). The tests compare with the regex itself.

use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Class {
    /// `\p{L}` or `\p{M}`.
    Word,
    /// `\p{N}`.
    Number,
    /// `\s`.
    Space,
    /// Everything else: punctuation and symbols.
    Sign,
}

/// First and last character of each range of `\p{L}`, `\p{M}` and `\p{N}`, in order.
static RANGES: LazyLock<Vec<(char, char, Class)>> = LazyLock::new(|| {
    let mut all = Vec::new();
    for (pattern, class) in [(r"[\p{L}\p{M}]", Class::Word), (r"\p{N}", Class::Number)] {
        let parsed = regex_syntax::parse(pattern).expect("a fixed pattern");
        let regex_syntax::hir::HirKind::Class(regex_syntax::hir::Class::Unicode(set)) = parsed.kind() else {
            unreachable!("{pattern} is a set of characters")
        };
        all.extend(set.ranges().iter().map(|range| (range.start(), range.end(), class)));
    }
    all.sort_unstable_by_key(|range| range.0);
    all
});

fn class(c: char) -> Class {
    if c.is_ascii() {
        return match c {
            'a'..='z' | 'A'..='Z' => Class::Word,
            '0'..='9' => Class::Number,
            _ if c.is_whitespace() => Class::Space,
            _ => Class::Sign,
        };
    }
    if c.is_whitespace() {
        return Class::Space;
    }
    let at = RANGES.partition_point(|range| range.0 <= c);
    match at.checked_sub(1).map(|at| RANGES[at]) {
        Some((_, last, class)) if c <= last => class,
        _ => Class::Sign,
    }
}

fn is_break(c: char) -> bool {
    matches!(c, '\r' | '\n')
}

/// Bytes at the start of `text` whose characters are all wanted.
fn run(text: &str, wanted: impl Fn(char) -> bool) -> usize {
    text.find(|c| !wanted(c)).unwrap_or(text.len())
}

/// `'s`, `'t`, `'re`, `'ve`, `'m`, `'ll`, `'d` in small or capital letters.
fn short_form(text: &str) -> Option<usize> {
    let rest = text.strip_prefix('\'')?.as_bytes();
    let starts = |end: &&[u8]| rest.len() >= end.len() && rest[..end.len()].eq_ignore_ascii_case(end);
    let ends: [&[u8]; 7] = [b"s", b"t", b"re", b"ve", b"m", b"ll", b"d"];
    ends.iter().find(|end| starts(end)).map(|end| 1 + end.len())
}

/// The length of the first piece. `text` is not empty.
fn first(text: &str) -> usize {
    if let Some(length) = short_form(text) {
        return length;
    }
    let c = text.chars().next().unwrap_or_default();
    let (width, kind) = (c.len_utf8(), class(c));
    let word = |text: &str| run(text, |c| class(c) == Class::Word);
    let signs = |text: &str| run(text, |c| class(c) == Class::Sign);
    match kind {
        Class::Word => return word(text),
        Class::Number => return width,
        _ => {}
    }
    // One sign or space goes with the word behind it.
    if !is_break(c) {
        let length = word(&text[width..]);
        if length > 0 {
            return width + length;
        }
    }
    let before = if c == ' ' { width } else { 0 };
    let length = signs(&text[before..]);
    if length > 0 {
        let end = before + length;
        return end + run(&text[end..], is_break);
    }
    let space = run(text, char::is_whitespace);
    if let Some(last) = text[..space].rfind(is_break) {
        return last + 1;
    }
    // The last space before other text stays for the next piece.
    let last = text[..space].chars().next_back().map_or(0, char::len_utf8);
    if space < text.len() && space > last { space - last } else { space }
}

pub fn split(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let (piece, after) = rest.split_at(first(rest));
        rest = after;
        Some(piece)
    })
}

#[cfg(test)]
mod tests {
    use super::split;
    use crate::tokenizer::QWEN35_RE;
    use tokenizers::pre_tokenizers::split::{Split, SplitPattern};
    use tokenizers::{OffsetReferential, OffsetType, PreTokenizedString, PreTokenizer, SplitDelimiterBehavior};

    fn usual() -> Split {
        Split::new(SplitPattern::Regex(QWEN35_RE.into()), SplitDelimiterBehavior::Isolated, false).unwrap()
    }

    fn same(usual: &Split, text: &str) -> bool {
        let mut cut = PreTokenizedString::from(text);
        usual.pre_tokenize(&mut cut).unwrap();
        let right = cut.get_splits(OffsetReferential::Original, OffsetType::Byte);
        split(text).eq(right.iter().map(|piece| piece.0))
    }

    #[test]
    fn marks_stay_with_their_letters() {
        let cut = |text| split(text).collect::<Vec<_>>();
        assert_eq!(cut("pa\u{30a} o\u{308}l"), ["pa\u{30a}", " o\u{308}l"]);
        assert_eq!(cut("ok ❤\u{fe0f}"), ["ok", " ❤", "\u{fe0f}"]);
        assert_eq!(cut("नमस्ते दुनिया"), ["नमस्ते", " दुनिया"]);
        assert_eq!(cut("a Ⅷ"), ["a", " ", "Ⅷ"]);
    }

    /// Characters that are newer than one of the two tables may differ; nothing else may.
    #[test]
    fn every_character_is_cut_as_by_the_regex() {
        let usual = usual();
        let all: Vec<char> = ('\0'..=char::MAX).collect();
        let mut other: Vec<char> = Vec::new();
        for some in all.chunks(4096) {
            let text = |some: &[char]| some.iter().flat_map(|&c| ['a', c, '.', c, ' ', c, c, '1']).collect::<String>();
            if !same(&usual, &text(some)) {
                other.extend(some.iter().filter(|&&c| !same(&usual, &text(&[c]))));
            }
        }
        println!("{} characters are cut differently: {:?}", other.len(), other.iter().map(|&c| c as u32).collect::<Vec<_>>());
        assert!(other.len() < 10_000 && other.iter().all(|&c| c as u32 > 0x7ff), "{other:?}");
    }

    #[test]
    fn random_text_is_cut_as_by_the_regex() {
        let usual = usual();
        let sets = [
            "abZ09 \n\r\t'sLlreVEmdT.,(){}<>_-åäöÅ",
            "a 中文。日本語かな한글🎉→—“”\n\u{a0}\u{3000}\u{2028}",
            "a ब\u{94d}\u{30a}\u{fe0f}\u{200b}\u{200d}.\n1Ⅷ²Ⓐª'",
        ];
        let mut dice = 7_u64;
        for set in sets.map(|set| set.chars().collect::<Vec<_>>()) {
            for _ in 0..20_000 {
                let text: String = (0..14).map(|_| {
                    dice ^= dice << 13;
                    dice ^= dice >> 7;
                    dice ^= dice << 17;
                    set[dice as usize % set.len()]
                }).collect();
                assert!(same(&usual, &text), "{text:?}: {:?}", split(&text).collect::<Vec<_>>());
            }
        }
    }
}
