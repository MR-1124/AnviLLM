//! Tables. Every cell is a block of its own, so a new word only lays out its cell, and a selection
//! crosses cells like it crosses messages.

use parley::layout::{Alignment, AlignmentOptions};
use parley::Layout;

use super::draw::Visible;
use super::frame::Scene;
use super::layout::SIDE_MARGIN;
use super::look::{CARD_BORDER, MUTED};
use super::{Block, Role, Transcript};
use crate::markdown::{Align, Cell, Kind, Style};
use crate::zoom::scale;
use crate::Panel;

/// Between two columns.
const GAP: f32 = 24.0;
/// Above and below the text of a row.
const PADDING: f32 = 7.0;
/// Longer texts are hard to read in a column that is narrower than this.
const READABLE: f32 = 150.0;

/// Where a cell is, and how much room its text wants.
#[derive(Clone, Copy, Default)]
pub(super) struct Slot {
    x: f32,
    /// Of the column. 0 until the whole table was measured.
    width: f32,
    /// Of the longest word, and of the text on one line.
    least: f32,
    most: f32,
    /// Of the whole table.
    table: f32,
}

impl Transcript {
    /// Place the table that begins at this block. Gives the first block after it and where that
    /// may begin.
    pub(super) fn place_table(&mut self, first: usize, left: f32, column: f32, top: f32) -> (usize, f32) {
        let rest = self.blocks[first + 1..].iter();
        let end = first + 1 + rest.take_while(|block| block.cell().is_some_and(|cell| (cell.row, cell.column) != (0, 0))).count();
        let mut wants: Vec<(f32, f32)> = Vec::new();
        for index in first..end {
            if self.blocks[index].height == 0.0 {
                self.blocks[index].slot = Slot::default();
                self.shape(index);
            }
            let Slot { least, most, .. } = self.blocks[index].slot;
            let at = self.blocks[index].cell().map_or(0, |cell| cell.column);
            wants.resize(wants.len().max(at + 1), (0.0, 0.0));
            wants[at] = (wants[at].0.max(least), wants[at].1.max(most));
        }
        let gaps = GAP * (wants.len() - 1) as f32;
        let words = wants.iter().map(|want| want.0).sum::<f32>();
        // A table with many columns may use the empty space at the right before words are broken.
        let room = column.max((words + gaps).min(self.width - left - SIDE_MARGIN));
        let widths = share(&wants, room - gaps);
        let table = widths.iter().sum::<f32>() + gaps;

        let mut y = top;
        let mut row = first;
        while row < end {
            let mut x = left;
            let mut height = 0.0_f32;
            let mut next = row;
            while next < end && (next == row || self.blocks[next].cell().is_some_and(|cell| cell.column > 0)) {
                let width = widths[next - row];
                self.fit(next, width);
                let block = &mut self.blocks[next];
                block.slot = Slot { x, table, ..block.slot };
                block.text_at = (x, y + PADDING);
                height = height.max(block.text_size.1);
                x += width + GAP;
                next += 1;
            }
            // All cells of a row are as tall as the tallest, so they come on screen together.
            for block in &mut self.blocks[row..next] {
                block.y = y;
                block.height = (height + 2.0 * PADDING).ceil();
            }
            y += self.blocks[row].height;
            row = next;
        }
        (end, y)
    }

    /// Give a cell the width of its column.
    fn fit(&mut self, index: usize, width: f32) {
        let block = &mut self.blocks[index];
        let before = std::mem::replace(&mut block.slot.width, width);
        if before == width {
            return;
        }
        // Text that is not on screen and stays on one line keeps its size.
        let one_line = block.slot.most <= width && (before == 0.0 || block.slot.most <= before);
        match block.layout.take() {
            Some(mut layout) => {
                block.wrap_cell(&mut layout);
                block.layout = Some(layout);
            }
            None if one_line => {}
            None => {
                self.shape(index);
                self.blocks[index].layout = None;
            }
        }
    }

    /// The cell of the same row that this place belongs to.
    pub(super) fn cell_at(&self, mut index: usize, x: f32) -> usize {
        while self.blocks[index].cell().is_some_and(|cell| cell.column > 0) && x < self.blocks[index].slot.x - GAP * 0.5 {
            index -= 1;
        }
        index
    }
}

impl Block {
    pub(super) fn cell(&self) -> Option<Cell> {
        match self.role {
            Role::Reply(Kind::Cell(cell)) => Some(cell),
            _ => None,
        }
    }

    /// Break the text of a cell into lines, or only measure it while the width is not known.
    pub(super) fn wrap_cell(&mut self, layout: &mut Layout<Style>) {
        if self.slot.width == 0.0 {
            let widths = layout.calculate_content_widths();
            self.slot.least = widths.min.ceil();
            self.slot.most = widths.max.ceil();
        }
        layout.break_all_lines((self.slot.width > 0.0).then_some(self.slot.width));
        let alignment = match self.cell().map(|cell| cell.align) {
            Some(Align::Center) => Alignment::Center,
            Some(Align::Right) => Alignment::Right,
            _ => Alignment::Left,
        };
        layout.align(alignment, AlignmentOptions::default());
        self.text_size = (layout.width().ceil(), layout.height());
        self.height = self.height.max(1.0);
    }

    /// A line above each row, drawn by its first cell. The one below the names is clearer.
    pub(super) fn push_row_line(&self, cell: Cell, scene: &Scene, out: &mut Visible) {
        if cell.column > 0 || cell.row == 0 || self.y > scene.end {
            return;
        }
        let color = if cell.row == 1 { MUTED.with_alpha(0.55) } else { CARD_BORDER };
        let (x, y, w) = (scene.left, self.y, self.slot.table);
        // Whole pixels, or some lines would be thicker than others.
        let h = scale().floor().max(1.0) / scale();
        out.panels.push(Panel { x, y, w, h, radius: 0.0, fill: color, border: color });
    }
}

/// What to put between two cells in copied text, so that it can be pasted into a spreadsheet.
pub(super) fn between(before: &Block, after: &Block) -> Option<&'static str> {
    let (before, after) = (before.cell()?, after.cell()?);
    match after.row {
        row if row == before.row => Some("\t"),
        0 => None,
        _ => Some("\n"),
    }
}

/// Widths of columns whose longest word and longest line are known. Short columns stay on one line
/// and the long ones share what is left. Where that is too little, all of them wrap.
fn share(wants: &[(f32, f32)], room: f32) -> Vec<f32> {
    let words = wants.iter().map(|want| want.0).sum::<f32>();
    let mut widths = vec![0.0; wants.len()];
    let mut open: Vec<usize> = (0..wants.len()).collect();
    let mut left = room;
    while !open.is_empty() {
        let fair = (left / open.len() as f32).floor();
        match open.iter().position(|at| wants[*at].1 <= fair) {
            Some(at) => {
                let at = open.remove(at);
                widths[at] = wants[at].1.max(1.0);
                left -= widths[at];
            }
            None if words > room => {
                open.iter().for_each(|at| widths[*at] = fair.max(1.0));
                break;
            }
            None if fair >= READABLE && open.iter().all(|at| wants[*at].0 <= fair) => {
                open.iter().for_each(|at| widths[*at] = fair);
                break;
            }
            None => {
                let wishes = wants.iter().map(|want| want.1 - want.0).sum::<f32>();
                let part = (room - words) / wishes;
                return wants.iter().map(|(least, most)| (least + (most - least) * part).floor().max(1.0)).collect();
            }
        }
    }
    widths
}

#[cfg(test)]
mod tests {
    use super::super::{Click, Message};
    use super::*;

    const SIZES: &str = "| Name | Size | What it is for |\n|---|--:|---|\n| small | 1 | quick answers |\n| large | 200 | long answers that need more than one line in a narrow window |";

    fn shown(text: &str, width: f32) -> Transcript {
        let mut transcript = Transcript::new(parley::FontContext::new());
        transcript.set_width(width);
        transcript.update(&[Message { text: text.into(), ..Message::default() }], false);
        transcript
    }

    #[test]
    fn short_columns_stay_whole_and_long_ones_share() {
        assert_eq!(share(&[(30.0, 50.0), (40.0, 60.0)], 700.0), [50.0, 60.0]);
        assert_eq!(share(&[(30.0, 50.0), (40.0, 900.0), (40.0, 800.0)], 650.0), [50.0, 300.0, 300.0]);
        assert_eq!(share(&[(400.0, 500.0), (40.0, 940.0)], 640.0), [420.0, 220.0]);
        assert_eq!(share(&[(40.0, 60.0), (40.0, 60.0), (60.0, 460.0)], 200.0), [42.0, 42.0, 114.0]);
        assert!(share(&[(300.0, 300.0); 4], 400.0).iter().all(|width| *width == 100.0));
    }

    #[test]
    fn cells_stand_in_rows_and_columns() {
        let transcript = shown(SIZES, 400.0);
        let cells = &transcript.blocks[..9];
        for (at, block) in cells.iter().enumerate() {
            assert_eq!(block.y, cells[at / 3 * 3].y);
            assert_eq!(block.slot.x, cells[at % 3].slot.x);
            assert_eq!(block.height, cells[at / 3 * 3].height);
        }
        assert!(cells[6].height > cells[3].height * 1.4, "the long text wraps");
        assert!(cells[2].slot.x + cells[2].slot.width <= 400.0);
        assert!(cells[3].y >= cells[0].y + cells[0].height);
    }

    #[test]
    fn a_selection_crosses_cells_and_copies_as_a_spreadsheet() {
        let mut transcript = shown(&format!("Sizes:\n{SIZES}\n\nEnd"), 800.0);
        transcript.select_all();
        let text = transcript.selected_text();
        assert!(text.starts_with("Sizes:\n\nName\tSize\tWhat it is for\nsmall\t1\tquick answers\nlarge\t"), "{text}");
        assert!(text.contains("window\n\nEnd"), "{text}");
        for (at, wanted) in ["small", "1", "quick answers"].into_iter().enumerate() {
            let Block { slot, y, .. } = &transcript.blocks[4 + at];
            transcript.press(slot.x + slot.width - 2.0, *y + 12.0, Click::Block);
            assert_eq!(transcript.selected_text(), wanted);
        }
    }

    /// Written word by word it ends up the same as laid out at once.
    #[test]
    fn a_table_that_grows() {
        let whole = shown(SIZES, 500.0);
        let mut growing = Transcript::new(parley::FontContext::new());
        growing.set_width(500.0);
        for end in (1..=SIZES.len()).step_by(3).chain([SIZES.len()]) {
            growing.update(&[Message { text: SIZES[..end].into(), ..Message::default() }], end < SIZES.len());
            growing.visible(0.0, 100.0);
        }
        assert_eq!(growing.height(), whole.height());
        for (one, other) in growing.blocks.iter().zip(&whole.blocks) {
            assert_eq!((one.text_at, one.text_size, one.slot.width), (other.text_at, other.text_size, other.slot.width));
        }
    }
}
