//! Turns the blocks on screen into the panels, texts and buttons that Slint draws.

use std::time::{Duration, Instant};

use parley::editing::{Cursor, Selection};
use parley::layout::Affinity;

use super::frame::Scene;
use super::reaction::is_emoji;
use super::look::{Look, INLINE_CODE, SELECTION};
use super::selection::Position;
use super::{Block, Role, Transcript};
use super::tools::Mark;
use crate::pulse::{Before, Spot};
use crate::markdown::Style;
use crate::{Chip, Panel, Shape, TextRun, Thumb};

/// Content is prepared this far outside the view so scrolling does not show gaps.
const OVERSCAN: f32 = 300.0;
/// The size of the squares that show that the model works, and their distance from what is above.
const SQUARES: f32 = 14.0;
const BELOW_QUESTION: f32 = 26.0;
const BELOW_TOOL: f32 = 14.0;
const BELOW_TEXT: f32 = 8.0;
/// Without new text for this long, the user should see that the model still works.
const PAUSE: Duration = Duration::from_secs(1);
/// Emoji reach below the line that letters stand on, and look too low beside them. This brings
/// their middle to the middle of the capitals. A part of the size of the text.
/// The emoji of Windows sit lower than those of Linux.
const EMOJI_LIFT: f32 = if cfg!(windows) { 0.34 } else { 0.14 };

#[derive(Default)]
pub struct Visible {
    pub panels: Vec<Panel>,
    pub runs: Vec<TextRun>,
    pub chips: Vec<Chip>,
    pub shapes: Vec<Shape>,
    pub thumbs: Vec<Thumb>,
    /// Where the reply is being written.
    pub pulse: Option<Spot>,
}

impl Transcript {
    /// Everything Slint should draw for this scroll position.
    pub fn visible(&mut self, scroll: f32, view_height: f32) -> Visible {
        self.changed = false;
        let top = scroll - OVERSCAN;
        let pinned = self.pinned(scroll + view_height);
        let bottom = pinned.map_or(scroll + view_height + OVERSCAN, Self::end_above);
        let place = pinned.map(|y| self.move_buttons(y));
        let (left, width) = self.column();
        let scene = Scene {
            left,
            width,
            top,
            end: bottom,
            spin: self.spin,
            emoji: self.emoji,
        };
        let selected = self.ordered_selection();
        let mut out = Visible::default();
        let count = self.blocks.len();
        for index in 0..count {
            let block = &self.blocks[index];
            let buttons = pinned.is_some() && matches!(block.role, Role::Buttons { .. });
            if block.y > bottom && !buttons || block.y + block.height < top {
                self.blocks[index].layout = None;
                continue;
            }
            if block.layout.is_none() {
                self.shape(index);
            }
            let block = &self.blocks[index];

            block.push_frame(index, &scene, &mut out);
            if let Some(selected) = selected {
                block.push_selection(index, selected, bottom, &mut out);
            }
            // The buttons are below the end of everything else.
            block.push_runs(top, if buttons { f32::MAX } else { bottom }, &mut out);
        }

        if let Some(y) = place {
            self.move_buttons(y);
        }
        if self.streaming {
            out.pulse = self.pulse(left);
        }
        out
    }

    /// Height below the last block that the squares need when they stand on a line of their own.
    pub(super) fn room_for_squares(&self) -> f32 {
        match self.blocks.last().map(|block| &block.role) {
            Some(role) if self.streaming && role.asked() => BELOW_QUESTION + SQUARES,
            Some(Role::Tool(line)) if self.streaming && line.mark != Mark::Working => BELOW_TOOL + SQUARES,
            Some(Role::Output | Role::Diff(_) | Role::Seen(_)) if self.streaming => BELOW_TOOL + SQUARES,
            _ => 0.0,
        }
    }

    /// New text has just arrived.
    pub fn wrote(&mut self) {
        self.wrote = Some(Instant::now());
    }

    /// The chat has to be drawn again. Thoughts that nobody sees are no reason, and nor is waiting,
    /// once the squares are there.
    pub fn stale(&self, squares: bool) -> bool {
        self.changed || self.streaming && !squares && self.pulse(0.0).is_some()
    }

    /// Where the squares are, while the user waits.
    fn pulse(&self, left: f32) -> Option<Spot> {
        let block = self.blocks.last()?;
        let end = block.y + block.height;
        let below = |distance| Some(Spot { x: left, y: end + distance, after: Before::Nothing });
        match &block.role {
            // A running tool has its own spinner, and a question waits for the user.
            Role::Tool(line) if line.mark == Mark::Working => None,
            Role::Buttons { .. } => None,
            role if role.asked() => below(BELOW_QUESTION),
            Role::Tool(_) | Role::Output | Role::Diff(_) | Role::Seen(_) => below(BELOW_TOOL),
            Role::ThinkingToggle { .. } => Some(Spot {
                x: block.text_at.0 + block.text_size.0 + 8.0,
                y: block.text_at.1 + (block.text_size.1 - SQUARES) * 0.5,
                after: Before::Thinking,
            }),
            // Moving text shows by itself that the model works.
            _ if self.wrote.is_some_and(|wrote| wrote.elapsed() < PAUSE) => None,
            // In the margin that is always there, so the text stays where it is.
            _ => Some(Spot { x: left, y: end + BELOW_TEXT, after: Before::Text }),
        }
    }
}

impl Block {
    fn push_selection(&self, index: usize, (from, to): (Position, Position), bottom: f32, out: &mut Visible) {
        let Some(layout) = self.layout.as_ref().filter(|_| self.selectable()) else {
            return;
        };
        if index < from.block || to.block < index {
            return;
        }
        let (tx, ty) = self.text_at;
        let start = if from.block == index { from.byte } else { 0 };
        let end = if to.block == index { to.byte } else { self.text.len() };
        let range = Selection::new(
            Cursor::from_byte_index(layout, start, Affinity::Downstream),
            Cursor::from_byte_index(layout, end, Affinity::Upstream),
        );
        range.geometry_with(layout, |rect, _| {
            if ty + rect.y1 as f32 > bottom {
                return;
            }
            out.panels.push(Panel {
                x: tx + rect.x0 as f32,
                y: ty + rect.y0 as f32,
                w: (rect.x1 - rect.x0) as f32,
                h: (rect.y1 - rect.y0) as f32,
                radius: 2.0,
                fill: SELECTION,
                border: SELECTION,
            });
        });
    }

    /// One Slint text per stretch of equal style on a line.
    fn push_runs(&self, top: f32, end: f32, out: &mut Visible) {
        let Some(layout) = &self.layout else {
            return;
        };
        let look = Look::of(&self.role);
        let (tx, ty) = self.text_at;
        for line in layout.lines() {
            let metrics = *line.metrics();
            let y = ty + metrics.block_min_coord;
            if y + metrics.line_height > end {
                break;
            }
            if y + metrics.line_height < top {
                continue;
            }
            let mut x = tx + metrics.offset;
            for run in line.runs() {
                let ascent = run.font_metrics().ascent;
                let descent = run.font_metrics().descent;
                let y = ty + metrics.baseline - ascent;
                let mut clusters = run.visual_clusters().peekable();
                while let Some(first) = clusters.next() {
                    let style = first.style().brush;
                    let mut range = first.text_range();
                    let mut advance = first.advance();
                    while let Some(next) = clusters.next_if(|next| next.style().brush == style) {
                        range.start = range.start.min(next.text_range().start);
                        range.end = range.end.max(next.text_range().end);
                        advance += next.advance();
                    }
                    let text = self.text[range].trim_end();
                    if !text.is_empty() {
                        let look = look.with(style);
                        if style.has(Style::CODE) {
                            out.panels.push(Panel {
                                x: x - 2.0,
                                y: y - 1.0,
                                w: advance + 4.0,
                                h: ascent + descent + 2.0,
                                radius: 4.0,
                                fill: INLINE_CODE,
                                border: INLINE_CODE,
                            });
                        }
                        let lift = if is_emoji(text) { EMOJI_LIFT * look.size } else { 0.0 };
                        out.runs.push(look.run(x, y - lift, text, look.color));
                    }
                    x += advance;
                }
            }
        }
    }
}
