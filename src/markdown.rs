//! Small Markdown reader for chat replies. It accepts unfinished text, because replies are
//! parsed again on every streamed token.

mod highlight;
mod table;

use std::ops::Range;

use self::highlight::highlight;
pub use self::table::{Align, Cell};
use crate::formulas::{self, Found};

/// Text style of a span. The low bits are flags, the rest is a syntax colour.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Style(pub u8);

impl Style {
    pub const BOLD: u8 = 1;
    pub const ITALIC: u8 = 2;
    pub const CODE: u8 = 4;
    pub const KEYWORD: u8 = 8;
    pub const STRING: u8 = 16;
    pub const COMMENT: u8 = 32;
    pub const NUMBER: u8 = 64;

    pub fn has(self, flag: u8) -> bool {
        self.0 & flag != 0
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    Paragraph,
    Heading,
    /// List item with its marker text ("•" or "2.").
    Item(String),
    /// Lines after ">".
    Quote,
    /// Code with its language label.
    Code(String),
    /// One cell of a table. The cells of a table follow each other, row by row.
    Cell(Cell),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Parsed {
    pub kind: Kind,
    pub text: String,
    pub spans: Vec<(Range<usize>, Style)>,
}

/// `writing` is true while more of the text may come.
pub fn parse(source: &str, writing: bool) -> Vec<Parsed> {
    let mut blocks = Vec::new();
    let mut paragraph = String::new();
    let mut lines = source.lines();
    let flush = |paragraph: &mut String, blocks: &mut Vec<Parsed>, writing: bool| {
        if !paragraph.is_empty() {
            blocks.push(inline(Kind::Paragraph, paragraph, writing));
            paragraph.clear();
        }
    };
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        let last = writing && lines.clone().next().is_none();
        if let Some(language) = trimmed.strip_prefix("```") {
            flush(&mut paragraph, &mut blocks, false);
            let mut code = String::new();
            for line in lines.by_ref() {
                if line.trim_start().starts_with("```") {
                    break;
                }
                if !code.is_empty() {
                    code.push('\n');
                }
                code.push_str(line);
            }
            let spans = highlight(&code);
            blocks.push(Parsed { kind: Kind::Code(language.trim().to_owned()), text: code, spans });
        } else if trimmed.is_empty() {
            flush(&mut paragraph, &mut blocks, false);
        } else if let Some(cells) = table::read(trimmed, &mut lines, writing) {
            flush(&mut paragraph, &mut blocks, false);
            blocks.extend(cells);
        } else if let Some(text) = heading(trimmed) {
            flush(&mut paragraph, &mut blocks, false);
            blocks.push(inline(Kind::Heading, text, last));
        } else if let Some((marker, text)) = list_item(trimmed) {
            flush(&mut paragraph, &mut blocks, false);
            blocks.push(inline(Kind::Item(marker), text, last));
        } else if quoted(trimmed).is_some() {
            flush(&mut paragraph, &mut blocks, false);
            let mut quote = String::new();
            let mut next = quoted(trimmed);
            while let Some(line) = next {
                let item = list_item(line);
                match (&item, line) {
                    (_, "") => quote.push_str("\n\n"),
                    (Some((marker, text)), _) => quote = format!("{}\n{marker} {text}", quote.trim_end()),
                    _ if quote.is_empty() || quote.ends_with('\n') => quote.push_str(line),
                    _ => quote = quote + " " + line,
                }
                next = lines.clone().next().and_then(|line| quoted(line.trim()));
                if next.is_some() {
                    lines.next();
                }
            }
            let last = writing && lines.clone().next().is_none();
            blocks.push(inline(Kind::Quote, quote.trim(), last));
        } else if formulas::starts_block(trimmed) {
            flush(&mut paragraph, &mut blocks, false);
            let mut formula = trimmed.to_owned();
            let mut open = !formulas::is_closed(&formula);
            while let Some(line) = lines.clone().next().filter(|line| open && !line.trim().is_empty()) {
                formula = formula + "\n" + line.trim();
                open = !formulas::is_closed(&formula);
                lines.next();
            }
            let last = writing && lines.clone().next().is_none();
            blocks.push(inline(Kind::Paragraph, &formula, last));
        } else {
            if !paragraph.is_empty() {
                paragraph.push(' ');
            }
            paragraph.push_str(trimmed);
        }
    }
    flush(&mut paragraph, &mut blocks, writing);
    // One that only holds the start of a formula.
    blocks.retain(|block| !matches!(block.kind, Kind::Paragraph | Kind::Quote) || !block.text.is_empty());
    blocks
}

fn heading(line: &str) -> Option<&str> {
    let text = line.trim_start_matches('#');
    (text.len() < line.len()).then(|| text.strip_prefix(' '))?
}

fn quoted(line: &str) -> Option<&str> {
    let text = line.strip_prefix('>')?;
    (text.is_empty() || text.starts_with(' ')).then(|| text.trim())
}

fn list_item(line: &str) -> Option<(String, &str)> {
    if let Some(text) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
        return Some(("•".to_owned(), text.trim_start()));
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let text = line[digits..].strip_prefix(". ")?;
    (digits > 0).then(|| (line[..=digits].to_owned(), text.trim_start()))
}

fn inline(kind: Kind, source: &str, writing: bool) -> Parsed {
    let mut text = String::with_capacity(source.len());
    let mut spans = Vec::new();
    let mut style = 0u8;
    let mut start = 0;
    let mut rest = source;
    while let Some(ch) = rest.chars().next() {
        let in_code = style & Style::CODE != 0;
        if !in_code && rest.starts_with("\\$") {
            text.push('$');
            rest = &rest[2..];
            continue;
        }
        if !in_code && matches!(ch, '$' | '\\') {
            let before = source[..source.len() - rest.len()].chars().next_back();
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
        let (flag, length) = if ch == '`' {
            (Style::CODE, 1)
        } else if !in_code && rest.starts_with("**") {
            (Style::BOLD, 2)
        } else if !in_code && ch == '*' && (style & Style::ITALIC != 0 || opens_italic(rest)) {
            (Style::ITALIC, 1)
        } else {
            text.push(ch);
            rest = &rest[ch.len_utf8()..];
            continue;
        };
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

fn opens_italic(rest: &str) -> bool {
    rest[1..].chars().next().is_some_and(|next| !next.is_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_blocks_and_inline_styles() {
        let blocks = parse("# Title\n\nSome **bold** and `code`.\n- one\n2. two\n```rust\nlet x = 1;\n```\nend", false);
        let kinds: Vec<_> = blocks.iter().map(|block| block.kind.clone()).collect();
        assert_eq!(
            kinds,
            [
                Kind::Heading,
                Kind::Paragraph,
                Kind::Item("•".into()),
                Kind::Item("2.".into()),
                Kind::Code("rust".into()),
                Kind::Paragraph,
            ]
        );
        assert_eq!(blocks[1].text, "Some bold and code.");
        assert_eq!(blocks[1].spans, [(5..9, Style(Style::BOLD)), (14..18, Style(Style::CODE))]);
    }

    #[test]
    fn quotes_are_one_block() {
        let blocks = parse("He said:\n> To be **or**\n> not.\n>\n> - one\n> 2. two\nOk, 3 > 2.", false);
        let texts: Vec<_> = blocks.iter().map(|block| (block.kind.clone(), block.text.as_str())).collect();
        let quote = "To be or not.\n• one\n2. two";
        assert_eq!(texts, [(Kind::Paragraph, "He said:"), (Kind::Quote, quote), (Kind::Paragraph, "Ok, 3 > 2.")]);
        assert!(parse(">", true).is_empty());
    }

    /// Streaming cuts the text anywhere, so every prefix must parse with valid spans.
    #[test]
    fn every_prefix_parses() {
        let source = "Hej **värld** *å* `x→y`\n1. a\n```rust\nlet s = \"å\\\"\\\\ö\"; // hé\nlet n = 1_000;\n```\n## Slut";
        for (end, _) in source.char_indices() {
            for block in parse(&source[..end], true) {
                for (range, _) in block.spans {
                    assert!(block.text.get(range).is_some());
                }
            }
        }
    }
}
