//! Lays out the text of the blocks and stacks them.

use parley::style::{FontStyle, FontWeight, LineHeight, OverflowWrap, StyleProperty};

use super::added::after_name;
use super::frame::{buttons_width, row_height};
use super::look::{family, Look};
use super::pause::BESIDE_CONTINUE;
use super::{Block, Role, Transcript};
use crate::markdown::Kind;

const COLUMN: f32 = 720.0;
pub(super) const SIDE_MARGIN: f32 = 28.0;
const TOP_MARGIN: f32 = 28.0;
const BOTTOM_MARGIN: f32 = 28.0;
/// Room for the line numbers beside changed lines.
pub(super) const DIFF_INSET: f32 = 62.0;
/// Blocks at the end of a chat that stay laid out when it opens.
const KEPT_AT_END: usize = 40;

impl Transcript {
    pub(super) fn column(&self) -> (f32, f32) {
        let width = (self.width - 2.0 * SIDE_MARGIN).clamp(120.0, COLUMN);
        (((self.width - width) * 0.5).round(), width)
    }

    /// Lay out blocks that have no size yet and stack everything vertically.
    pub(super) fn place(&mut self) {
        let (left, width) = self.column();
        let mut y = TOP_MARGIN;
        let mut index = 0;
        while index < self.blocks.len() {
            if self.blocks[index].cell().is_some() {
                let previous = index.checked_sub(1).map(|i| &self.blocks[i]);
                let top = y + gap_between(previous, &self.blocks[index]);
                (index, y) = self.place_table(index, left, width, top);
                continue;
            }
            if self.blocks[index].height == 0.0 {
                self.shape(index);
                // Only the size is needed for now, except near the end, which is often on screen.
                if index + KEPT_AT_END < self.blocks.len() {
                    self.blocks[index].layout = None;
                }
            }
            let previous = index.checked_sub(1).map(|i| &self.blocks[i]);
            let gap = gap_between(previous, &self.blocks[index]);
            y += gap;
            let block = &mut self.blocks[index];
            block.y = y;
            block.text_at = match &block.role {
                Role::User { .. } => (left + width - block.text_size.0 - 16.0, y + 10.0),
                Role::File { open, .. } => (left + width - block.text_size.0 - after_name(*open), y + 8.0),
                Role::ThinkingToggle { .. } => (left + 18.0, y),
                Role::Thinking | Role::Reply(Kind::Quote) => (left + 18.0, y),
                Role::Reply(Kind::Item(_)) => (left + 28.0, y),
                Role::Reply(Kind::Code(_)) => (left + 16.0, y + 38.0),
                Role::Tool(line) => (left + line.inset(), y),
                Role::Changed(line) => (left + line.inset(), y),
                Role::Output | Role::FileText => (left + 14.0, y + 10.0),
                Role::Diff(_) => (left + DIFF_INSET, y + 8.0),
                Role::Continue => (left + BESIDE_CONTINUE, y + 7.0),
                Role::Buttons { for_chat } => (left + buttons_width(*for_chat) + 12.0, y + 7.0),
                _ => (left, y),
            };
            y += block.height;
            index += 1;
        }
        self.height = y + self.room_for_squares() + BOTTOM_MARGIN;
    }

    pub(super) fn shape(&mut self, index: usize) {
        let (_, column) = self.column();
        let block = &mut self.blocks[index];
        let look = Look::of(&block.role);
        let mut builder = self.context.ranged_builder(&mut self.fonts, &block.text, 1.0, false);
        builder.push_default(family(look.family));
        builder.push_default(StyleProperty::FontSize(look.size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(look.weight)));
        builder.push_default(LineHeight::FontSizeRelative(look.line_height));
        // The columns of a table are made for whole words.
        let wrap = if block.cell().is_some() { OverflowWrap::BreakWord } else { OverflowWrap::Anywhere };
        builder.push_default(StyleProperty::OverflowWrap(wrap));
        for (range, style) in &block.spans {
            let look = look.with(*style);
            builder.push(StyleProperty::Brush(*style), range.clone());
            builder.push(family(look.family), range.clone());
            builder.push(StyleProperty::FontSize(look.size), range.clone());
            builder.push(StyleProperty::FontWeight(FontWeight::new(look.weight)), range.clone());
            if look.italic {
                builder.push(StyleProperty::FontStyle(FontStyle::Italic), range.clone());
            }
        }
        let mut layout = builder.build(&block.text);
        if block.cell().is_some() {
            block.wrap_cell(&mut layout);
            block.layout = Some(layout);
            return;
        }
        let (inset, extra) = match &block.role {
            Role::User { reaction } => {
                (column * 0.2 + 32.0, if reaction.is_some() { 34.0 } else { 20.0 })
            }
            Role::File { open, .. } => (column * 0.2 + 32.0 + after_name(*open), 16.0),
            Role::ThinkingToggle { .. } | Role::Thinking | Role::Reply(Kind::Quote) => (18.0, 0.0),
            Role::Reply(Kind::Item(_)) => (28.0, 0.0),
            Role::Reply(Kind::Code(_)) => (32.0, 52.0),
            Role::Tool(line) => (line.inset(), 0.0),
            Role::Changed(line) => (line.taken(), 0.0),
            Role::Output | Role::FileText => (28.0, 20.0),
            Role::Diff(_) => (DIFF_INSET + 12.0, 16.0),
            Role::Continue => (BESIDE_CONTINUE, 16.0),
            Role::Buttons { for_chat } => (buttons_width(*for_chat) + 12.0, 16.0),
            _ => (0.0, 0.0),
        };
        layout.break_all_lines(Some(column - inset));
        if let Role::Pictures(pictures) | Role::Seen(pictures) = &block.role {
            block.text_size = (0.0, 0.0);
            block.height = row_height(pictures);
            block.layout = Some(layout);
            return;
        }
        block.text_size = (layout.width().ceil(), layout.height());
        block.height = (layout.height() + extra).ceil().max(1.0);
        block.layout = Some(layout);
    }
}

fn gap_between(previous: Option<&Block>, block: &Block) -> f32 {
    let Some(previous) = previous else {
        return 0.0;
    };
    if previous.message == block.message && (previous.role.asked() || block.role.asked()) {
        return 8.0;
    }
    // All parts of one answer stay together, also when tools ran in between.
    if previous.role.asked() || block.role.asked() {
        return 26.0;
    }
    match (&previous.role, &block.role) {
        (Role::Reply(Kind::Item(_)), Role::Reply(Kind::Item(_))) => 6.0,
        (_, Role::Reply(Kind::Heading)) => 24.0,
        (Role::Reply(Kind::Heading), _) => 10.0,
        (_, Role::Footer | Role::Tidied) => 18.0,
        (Role::Tool(_), Role::Tool(_)) | (Role::Changed(_), Role::Changed(_)) => 7.0,
        (Role::Tool(_), Role::Output | Role::Diff(_) | Role::Seen(_)) => 8.0,
        (Role::Question, _) | (_, Role::More { .. }) => 10.0,
        (_, Role::Buttons { .. } | Role::Continue) => 12.0,
        _ => 14.0,
    }
}
