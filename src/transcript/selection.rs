//! Selecting text with the mouse, across messages, lists and code.

use parley::editing::{Cursor, Selection};

use super::{table, Block, Role, Transcript};
use crate::markdown::Kind;

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub(super) struct Position {
    pub(super) block: usize,
    pub(super) byte: usize,
}

pub enum Click {
    Single,
    Word,
    Block,
}

impl Transcript {
    fn position_at(&mut self, x: f32, y: f32) -> Option<Position> {
        let index = self
            .blocks
            .iter()
            .rposition(|block| block.selectable() && block.y <= y)
            .or_else(|| self.blocks.iter().position(Block::selectable))?;
        let index = self.cell_at(index, x);
        if self.blocks[index].layout.is_none() {
            self.shape(index);
        }
        let block = &self.blocks[index];
        let layout = block.layout.as_ref()?;
        let cursor = Cursor::from_point(layout, x - block.text_at.0, y - block.text_at.1);
        Some(Position { block: index, byte: cursor.index() })
    }

    pub fn press(&mut self, x: f32, y: f32, click: Click) {
        let Some(at) = self.position_at(x, y) else {
            self.selection = None;
            return;
        };
        let block = &self.blocks[at.block];
        let range = match (click, &block.layout) {
            (Click::Word, Some(layout)) => {
                Selection::word_from_point(layout, x - block.text_at.0, y - block.text_at.1)
                    .text_range()
            }
            (Click::Block, _) => 0..block.text.len(),
            _ => at.byte..at.byte,
        };
        self.selection = Some((
            Position { byte: range.start, ..at },
            Position { byte: range.end, ..at },
        ));
    }

    pub fn drag(&mut self, x: f32, y: f32) {
        if let (Some((anchor, _)), Some(focus)) = (self.selection, self.position_at(x, y)) {
            self.selection = Some((anchor, focus));
        }
    }

    pub fn select_all(&mut self) {
        let first = self.blocks.iter().position(Block::selectable);
        let last = self.blocks.iter().rposition(Block::selectable);
        if let (Some(first), Some(last)) = (first, last) {
            let end = Position { block: last, byte: self.blocks[last].text.len() };
            self.selection = Some((Position { block: first, byte: 0 }, end));
        }
    }

    pub fn clear_selection(&mut self) -> bool {
        self.has_selection() && self.selection.take().is_some()
    }

    pub fn has_selection(&self) -> bool {
        self.selection.is_some_and(|(from, to)| from != to)
    }

    pub(super) fn ordered_selection(&self) -> Option<(Position, Position)> {
        self.selection
            .filter(|(from, to)| from != to)
            .map(|(from, to)| if from <= to { (from, to) } else { (to, from) })
    }

    pub fn selected_text(&self) -> String {
        let Some((from, to)) = self.ordered_selection() else {
            return String::new();
        };
        let mut out = String::new();
        let mut previous: Option<&Block> = None;
        for index in from.block..=to.block {
            let block = &self.blocks[index];
            if !block.selectable() {
                continue;
            }
            let start = if index == from.block { from.byte } else { 0 };
            let end = if index == to.block { to.byte } else { block.text.len() };
            if let Some(previous) = previous {
                let list = matches!(previous.role, Role::Reply(Kind::Item(_)))
                    && matches!(block.role, Role::Reply(Kind::Item(_)));
                let between = table::between(previous, block);
                out.push_str(between.unwrap_or(if list { "\n" } else { "\n\n" }));
            }
            if let (Role::Reply(Kind::Item(marker)), 0) = (&block.role, start) {
                out.push_str(if marker == "•" { "-" } else { marker });
                out.push(' ');
            }
            match block.cell() {
                Some(_) => out.push_str(&block.text[start..end].replace('\n', " ")),
                None => out.push_str(&block.text[start..end]),
            }
            previous = Some(block);
        }
        out
    }
}
