//! Tables as Markdown.

/// A row can be this wide at most, whatever the file says about joined cells.
const MOST_CELLS: usize = 200;
/// A table can write this many characters into the text in all.
const MOST_WRITTEN: usize = 1_000_000;

#[derive(Default)]
pub struct Table {
    rows: Vec<Vec<String>>,
    cut: bool,
}

impl Table {
    pub fn row(&mut self) {
        self.rows.push(Vec::new());
    }

    /// `span` is how many columns the cell covers.
    pub fn cell(&mut self, paragraphs: &[String], span: usize) {
        let Some(row) = self.rows.last_mut() else { return };
        if row.len() >= MOST_CELLS {
            self.cut = true;
            return;
        }
        let text = paragraphs.iter().map(|text| text.trim()).filter(|text| !text.is_empty()).collect::<Vec<_>>().join("\n");
        row.push(text);
        let more = span.clamp(1, MOST_CELLS) - 1;
        let room = MOST_CELLS.saturating_sub(row.len());
        self.cut |= more > room;
        row.extend(std::iter::repeat_n(String::new(), more.min(room)));
    }

    /// Lines of their own. A frame around text, which is a table with one column, is only its text.
    pub fn lines(self) -> (Vec<String>, bool) {
        let columns = self.rows.iter().map(Vec::len).max().unwrap_or(0);
        let filled = self.rows.into_iter().filter(|row| row.iter().any(|cell| !cell.is_empty()));
        let (mut lines, mut written, mut cut) = (Vec::new(), 0, self.cut);
        if columns < 2 {
            'rows: for row in filled {
                for cell in row.into_iter().filter(|cell| !cell.is_empty()) {
                    if written + cell.len() > MOST_WRITTEN {
                        cut = true;
                        break 'rows;
                    }
                    written += cell.len();
                    lines.push(cell);
                }
            }
            return (lines, cut);
        }
        for row in filled {
            let mut line = String::from("|");
            for at in 0..columns {
                let cell = row.get(at).map_or("", String::as_str);
                line.push_str(&format!(" {} |", cell.replace('|', "\\|").replace('\n', "<br>")));
            }
            if written + line.len() > MOST_WRITTEN {
                cut = true;
                break;
            }
            written += line.len();
            lines.push(line);
            if lines.len() == 1 {
                let rule = format!("|{}", "---|".repeat(columns));
                if written + rule.len() > MOST_WRITTEN {
                    cut = true;
                    break;
                }
                written += rule.len();
                lines.push(rule);
            }
        }
        (lines, cut)
    }
}
