//! Tables: a line of names, a line of dashes and the rows below, with "|" between the cells.

use std::str::Lines;

use super::{inline, Kind, Parsed};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// Place in the table. Row 0 holds the names of the columns.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cell {
    pub row: usize,
    pub column: usize,
    pub align: Align,
}

/// The cells of the table that begins with `first`, row by row, and `lines` moves past it.
/// `None` when no table begins here.
pub fn read(first: &str, lines: &mut Lines, writing: bool) -> Option<Vec<Parsed>> {
    if !first.contains('|') {
        return None;
    }
    let mut ahead = lines.clone();
    let dashes = ahead.next().map(str::trim);
    let last = writing && ahead.clone().next().is_none();
    let aligns = match dashes {
        // While it is written, a line like this is almost always the start of a table.
        None if writing && first.starts_with('|') => Vec::new(),
        Some(dashes) => match alignment(dashes) {
            Some(aligns) => aligns,
            None if last && dashes.chars().all(|sign| "|-: ".contains(sign)) => Vec::new(),
            None => return None,
        },
        None => return None,
    };
    *lines = ahead;
    let names = fit(first, aligns.len());
    let columns = names.len().max(aligns.len());
    let mut cells = Vec::new();
    let mut put = |row, texts: Vec<String>, writing| {
        let written = texts.len();
        for column in 0..columns {
            let align = aligns.get(column).copied().unwrap_or_default();
            let text = texts.get(column).map_or("", String::as_str);
            let kind = Kind::Cell(Cell { row, column, align });
            cells.push(inline(kind, text, writing && column + 1 == written));
        }
    };
    put(0, names, writing && dashes.is_none());
    let mut row = 0;
    while let Some(line) = lines.clone().next().map(str::trim).filter(|line| line.contains('|') && !line.starts_with("```")) {
        lines.next();
        row += 1;
        let mut texts = fit(line, columns);
        if texts.len() > columns {
            // Nothing the model wrote gets lost.
            let rest = texts.split_off(columns - 1).join(" | ");
            texts.push(rest);
        }
        put(row, texts, writing && lines.clone().next().is_none());
    }
    Some(cells)
}

/// What a line like "|:--|--:|" says about the columns.
fn alignment(line: &str) -> Option<Vec<Align>> {
    let one = |cell: &String| {
        let dashes = cell.trim_start_matches(':').trim_end_matches(':');
        let valid = !dashes.is_empty() && dashes.bytes().all(|byte| byte == b'-') && cell.len() <= dashes.len() + 2;
        valid.then(|| match (cell.starts_with(':'), cell.ends_with(':')) {
            (true, true) => Align::Center,
            (false, true) => Align::Right,
            _ => Align::Left,
        })
    };
    line.contains('|').then(|| split(line, false).iter().map(one).collect())?
}

/// Models forget that "|" in code and formulas needs a "\" here. A row with too many cells is read
/// again without splitting those.
fn fit(line: &str, columns: usize) -> Vec<String> {
    let cells = split(line, false);
    if cells.len() > columns && columns > 0 {
        let whole = split(line, true);
        if whole.len() == columns {
            return whole;
        }
    }
    cells
}

fn split(line: &str, keep_code: bool) -> Vec<String> {
    let line = line.strip_prefix('|').unwrap_or(line);
    let mut cells = vec![String::new()];
    // The sign that ends the code or formula.
    let mut inside = None;
    let mut signs = line.chars().peekable();
    while let Some(sign) = signs.next() {
        let cell = cells.last_mut().expect("starts with one");
        match sign {
            '\\' if signs.next_if_eq(&'|').is_some() => cell.push('|'),
            '|' if inside.is_none() => {
                if signs.peek().is_some() {
                    cells.push(String::new());
                }
            }
            _ => {
                if keep_code && matches!(sign, '`' | '$') {
                    match inside {
                        None => inside = Some(sign),
                        Some(end) if end == sign => inside = None,
                        Some(_) => {}
                    }
                }
                cell.push(sign);
            }
        }
    }
    let clean = |cell: &String| {
        let lines = cell.replace("<br/>", "<br>").replace("<br />", "<br>");
        lines.split("<br>").map(str::trim).collect::<Vec<_>>().join("\n")
    };
    cells.iter().map(clean).collect()
}

#[cfg(test)]
mod tests {
    use super::super::{parse, Style};
    use super::*;

    /// The rows with "/" between the cells, and other blocks as they are.
    fn rows(source: &str, writing: bool) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for block in parse(source, writing) {
            match block.kind {
                Kind::Cell(cell) if cell.column > 0 => *out.last_mut().unwrap() += &format!("/{}", block.text),
                _ => out.push(block.text),
            }
        }
        out
    }

    #[test]
    fn reads_a_table_between_text() {
        let source = "Here:\n| Name | Size |\n|:--|--:|\n| **a** | 1 |\n| b |\nDone.";
        assert_eq!(rows(source, false), ["Here:", "Name/Size", "a/1", "b/", "Done."]);
        let blocks = parse(source, false);
        assert_eq!(blocks[2].kind, Kind::Cell(Cell { row: 0, column: 1, align: Align::Right }));
        assert_eq!(blocks[3].spans, [(0..1, Style(Style::BOLD))]);
        assert_eq!(rows("a | b\n--|:-:\n1 | 2", false), ["a/b", "1/2"], "also without the outer ones");
    }

    #[test]
    fn a_line_in_a_cell_is_not_always_a_border() {
        let head = "| A | B |\n|---|---|\n";
        assert_eq!(rows(&format!("{head}| x \\| y | 2 |"), false)[1], "x | y/2");
        assert_eq!(rows(&format!("{head}| `x | y` | 2 |"), false)[1], "x | y/2");
        assert_eq!(rows(&format!("{head}| $5 | $6 |"), false)[1], "$5/$6");
        assert_eq!(rows(&format!("{head}| 1 | 2 | 3 |"), false)[1], "1/2 | 3");
        assert_eq!(rows(&format!("{head}| one<br>two | 2 |"), false)[1], "one\ntwo/2");
    }

    #[test]
    fn other_lines_stay_text() {
        assert_eq!(rows("a | b", false), ["a | b"]);
        assert_eq!(rows("| a | b |\nmore", false), ["| a | b | more"]);
        assert_eq!(rows("a | b\n---", false), ["a | b ---"]);
        assert_eq!(rows("```\n| a |\n|---|\n```", false), ["| a |\n|---|"]);
    }

    /// Dashes and borders never show while a table is written, and the columns stay.
    #[test]
    fn a_table_that_is_being_written() {
        let source = "| Name | Size |\n|:-----|-----:|\n| a | 10 |\n| b | 20 |";
        for end in 1..=source.len() {
            let blocks = parse(&source[..end], true);
            assert!(blocks.iter().all(|block| matches!(block.kind, Kind::Cell(_))), "{}", &source[..end]);
            assert!(blocks.iter().all(|block| !block.text.contains(['|', '-'])), "{}", &source[..end]);
            assert!(end < 16 || blocks.len() % 2 == 0);
        }
    }
}
