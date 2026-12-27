//! The bubbles, cards, marks and buttons around the text.

use super::draw::Visible;
use super::layout::DIFF_INSET;
use super::page_check::push_seen;
use super::look::{
    Look, ADDED, BUBBLE, CARD, CARD_BORDER, DONE, FAILED, MUTED, REMOVED, TEXT, WINDOW,
};
use super::tools::{Mark, ToolLine};
use super::{Block, Role};
use crate::fonts::face;
use crate::markdown::Kind;
use crate::pictures::Picture;
use crate::tools::Change;
use crate::{Chip, Panel, Shape, Thumb};

/// Label, width and look of the buttons under a question.
const BUTTONS: [(&str, f32, i32); 3] =
    [("Allow", 70.0, 1), ("Allow for this chat", 142.0, 2), ("Deny", 62.0, 2)];
const BUTTON_GAP: f32 = 8.0;

fn buttons(for_chat: bool) -> impl Iterator<Item = (usize, (&'static str, f32, i32))> {
    BUTTONS.into_iter().enumerate().filter(move |(at, _)| for_chat || *at != 1)
}

pub(super) fn buttons_width(for_chat: bool) -> f32 {
    buttons(for_chat).map(|(_, (_, width, _))| width + BUTTON_GAP).sum::<f32>() - BUTTON_GAP
}

/// What the blocks have in common while they are drawn.
pub(super) struct Scene {
    pub(super) left: f32,
    pub(super) width: f32,
    /// Lines outside of these are left out.
    pub(super) top: f32,
    pub(super) end: f32,
    pub(super) spin: usize,
    pub(super) emoji: &'static str,
}

fn card(x: f32, y: f32, w: f32, h: f32) -> Panel {
    Panel { x, y, w, h, radius: 12.0, fill: CARD, border: CARD_BORDER }
}

/// Pictures are drawn at two thirds, so they stay sharp on a screen at 150 %.
pub(super) fn picture_size(picture: &Picture) -> (f32, f32) {
    let size = picture.small.size();
    (size.width as f32 / 1.5, size.height as f32 / 1.5)
}

pub(super) fn row_height(pictures: &[Picture]) -> f32 {
    pictures.iter().map(|picture| picture_size(picture).1).fold(1.0, f32::max)
}

/// The row ends at the right edge, like the bubble below it. When it is too long, the first
/// ones are cut off by the pictures after them.
fn push_pictures(pictures: &[Picture], right: f32, y: f32, out: &mut Visible) {
    let mut x = right;
    for picture in pictures.iter().rev() {
        let (w, h) = picture_size(picture);
        x -= w;
        out.thumbs.push(Thumb { x, y, w, h, image: picture.small.clone(), name: picture.name.as_str().into() });
        x -= 8.0;
    }
}

fn push_reaction(
    x: f32,
    y: f32,
    (emoji, family): (&str, &'static str),
    out: &mut Visible,
) {
    let (w, h, radius) = (34.0, 26.0, 13.0);
    // The ring in the window's colour separates it from the bubble.
    out.panels.push(Panel { x, y, w, h, radius, fill: BUBBLE, border: WINDOW });
    let look = Look { family, size: 14.0, ..Look::of(&Role::Footer) };
    out.runs.push(look.run(x + 8.0, y + 4.0, emoji, TEXT));
}

impl Block {
    /// The bubble, card, bullet or button that belongs to this kind of block.
    pub(super) fn push_frame(
        &self,
        index: usize,
        scene: &Scene,
        out: &mut Visible,
    ) {
        let &Scene { left, width, spin, emoji: font, .. } = scene;
        let look = Look::of(&self.role);
        let (tx, ty) = self.text_at;
        match &self.role {
            Role::User { reaction } => {
                let below = if reaction.is_some() { 14.0 } else { 0.0 };
                out.panels.push(Panel {
                    x: tx - 16.0,
                    y: self.y,
                    w: self.text_size.0 + 32.0,
                    h: self.height - below,
                    radius: 14.0,
                    fill: BUBBLE,
                    border: BUBBLE,
                });
                if let Some(emoji) = reaction {
                    push_reaction(tx - 10.0, self.y + self.height - 26.0, (emoji, font), out);
                }
            }
            Role::File { open, .. } => self.push_file(*open, index, out),
            Role::Thinking | Role::Reply(Kind::Quote) => out.panels.push(Panel {
                x: left + 5.0,
                y: self.y,
                w: 2.0,
                h: self.height,
                radius: 1.0,
                fill: CARD_BORDER,
                border: CARD_BORDER,
            }),
            Role::ThinkingToggle { open } => out.chips.push(Chip {
                button: 0,
                style: 0,
                x: left - 6.0,
                y: self.y - 4.0,
                w: 24.0 + self.text_size.0 + 10.0,
                h: self.height + 8.0,
                icon: if *open { 1 } else { 0 },
                label: "".into(),
                block: index as i32,
            }),
            Role::Reply(Kind::Item(marker)) => {
                let line = self.layout.as_ref().and_then(|layout| layout.lines().next());
                let baseline = line.map_or(0.0, |line| line.metrics().baseline);
                let (ascent, _) = look.metrics();
                out.runs.push(look.run(left + 6.0, ty + baseline - ascent, marker, TEXT));
            }
            Role::Reply(Kind::Code(language)) => {
                out.panels.push(card(left, self.y, width, self.height));
                let label = Look { family: face().family, size: 12.0, ..look };
                out.runs.push(label.run(left + 16.0, self.y + 12.0, language, MUTED));
                out.chips.push(Chip {
                button: 0,
                style: 0,
                    x: left + width - 68.0,
                    y: self.y + 6.0,
                    w: 60.0,
                    h: 26.0,
                    icon: 2,
                    label: "Copy".into(),
                    block: index as i32,
                });
            }
            Role::Reply(Kind::Cell(cell)) => self.push_row_line(*cell, scene, out),
            Role::Tool(line) => self.push_tool(line, index, left, spin, out),
            Role::More { open, .. } => out.chips.push(Chip {
                button: 0,
                style: 0,
                x: left - 6.0,
                y: self.y - 4.0,
                w: self.text_size.0 + 36.0,
                h: self.height + 8.0,
                icon: if *open { 4 } else { 3 },
                label: "".into(),
                block: index as i32,
            }),
            Role::Output | Role::FileText => out.panels.push(card(left, self.y, width, self.height)),
            Role::Diff(lines) => self.push_changes(lines, scene, out),
            Role::Pictures(pictures) => push_pictures(pictures, left + width, self.y, out),
            Role::Seen(pictures) => push_seen(pictures, left, self.y, out),
            Role::Buttons { for_chat } => self.push_buttons(*for_chat, index, left, out),
            Role::Changed(line) => self.push_changed(line, index, left, out),
            Role::Continue => self.push_continue(index, left, out),
            _ => {}
        }
    }

    fn push_tool(&self, line: &ToolLine, index: usize, left: f32, spin: usize, out: &mut Visible) {
        let color = match line.mark {
            Mark::Done => DONE,
            Mark::Failed => FAILED,
            Mark::Working | Mark::Left => MUTED,
        };
        out.shapes.push(Shape {
            x: left + line.inset() - 22.0,
            y: self.y + (self.height - 14.0) * 0.5,
            commands: line.mark.shape(spin).into(),
            color,
        });
        if let Some(open) = line.open {
            out.chips.push(Chip {
                x: left + line.inset() - 28.0,
                y: self.y - 4.0,
                w: self.text_size.0 + 56.0,
                h: self.height + 8.0,
                icon: if open { 4 } else { 3 },
                label: "".into(),
                block: index as i32,
                button: 0,
                style: 0,
            });
        }
        if line.file {
            self.push_open(line, index, left, out);
        }
    }

    /// Green and red behind the lines, and their numbers beside them.
    fn push_changes(
        &self,
        changes: &[(Change, Option<usize>)],
        &Scene { left, width, top, end, .. }: &Scene,
        out: &mut Visible,
    ) {
        out.panels.push(card(left, self.y, width, self.height.min(end - self.y)));
        let Some(layout) = &self.layout else {
            return;
        };
        let look = Look { size: 11.5, ..Look::of(&self.role) };
        let mut shown = None;
        // Changed lines before this place in the text.
        let (mut at, mut counted) = (0, 0);
        for line in layout.lines() {
            // A long line wraps, so one changed line can cover several on screen.
            let start = line.text_range().start.max(counted);
            at += self.text[counted..start].matches('\n').count();
            counted = start;
            let Some(&(change, number)) = changes.get(at) else {
                continue;
            };
            let (y, baseline) = (line.metrics().block_min_coord, line.metrics().baseline);
            let y = self.text_at.1 + y;
            let height = line.metrics().line_height;
            if y + height > end {
                break;
            }
            if y + height < top {
                continue;
            }
            let (fill, sign) = match change {
                Change::Same => (None, " "),
                Change::Added => (Some(ADDED), "+"),
                Change::Removed => (Some(REMOVED), "-"),
            };
            if let Some(fill) = fill {
                out.panels.push(Panel {
                    x: left + 1.0,
                    y,
                    w: width - 2.0,
                    h: height,
                    radius: 0.0,
                    fill,
                    border: fill,
                });
            }
            if shown.replace(at) != Some(at) {
                let number = number.map_or(String::new(), |number| number.to_string());
                let y = self.text_at.1 + baseline - look.metrics().0;
                let text = format!("{number:>4} {sign}");
                out.runs.push(look.run(left + DIFF_INSET - 50.0, y, &text, MUTED));
            }
        }
    }

    fn push_buttons(&self, for_chat: bool, index: usize, left: f32, out: &mut Visible) {
        let mut x = left;
        for (button, (label, w, style)) in buttons(for_chat) {
            out.chips.push(Chip {
                x,
                y: self.y,
                w,
                h: 32.0,
                icon: 2,
                label: label.into(),
                block: index as i32,
                button: button as i32,
                style,
            });
            x += w + BUTTON_GAP;
        }
    }
}
