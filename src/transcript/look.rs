//! Fonts, sizes and colours of the conversation.

use std::borrow::Cow;

use parley::style::{FontFamily, FontFamilyName, GenericFamily, StyleProperty};
use parley::FontContext;
use slint::Color;

use super::Role;
use crate::fonts::{answer_face, face, MONO, MONO_METRICS};
use crate::markdown::{Kind, Style};
use crate::palette::COLORS;
use crate::TextRun;

/// The system's colour emojis, so none have to be bundled. Slint stops the program when it is
/// asked for a font that isn't there, so this looks first.
pub(super) fn emoji_family(fonts: &mut FontContext) -> &'static str {
    let families = ["Segoe UI Emoji", "Noto Color Emoji"];
    let found = families.into_iter().find(|name| fonts.collection.family_id(name).is_some());
    found.unwrap_or(face().family)
}

pub(super) const WINDOW: Color = COLORS.window;
pub(super) const ADDED: Color = COLORS.added;
pub(super) const REMOVED: Color = COLORS.removed;
pub(super) const DONE: Color = Color::from_rgb_u8(0x86, 0xb5, 0x93);
pub(super) const FAILED: Color = Color::from_rgb_u8(0xe0, 0x7a, 0x6c);
pub(super) const TEXT: Color = COLORS.text;
pub(super) const MUTED: Color = COLORS.muted;
pub(super) const CODE_TEXT: Color = COLORS.code;
pub(super) const CARD: Color = COLORS.card;
pub(super) const CARD_BORDER: Color = COLORS.line;
pub(super) const BUBBLE: Color = COLORS.bubble;
pub(super) const INLINE_CODE: Color = COLORS.inline_code;
pub(super) const SELECTION: Color = COLORS.selection;

/// Font, size and colour for a stretch of text.
#[derive(Clone, Copy)]
pub(super) struct Look {
    pub(super) family: &'static str,
    pub(super) size: f32,
    pub(super) weight: f32,
    pub(super) italic: bool,
    pub(super) line_height: f32,
    pub(super) color: Color,
}

impl Look {
    pub(super) fn of(role: &Role) -> Self {
        let body = Self {
            family: face().family,
            size: face().size,
            weight: 400.0,
            italic: false,
            line_height: face().line_height,
            color: TEXT,
        };
        let font = answer_face();
        let answer = Self { family: font.family, size: font.size, line_height: font.line_height, ..body };
        match role {
            Role::User { .. } => body,
            Role::ThinkingToggle { .. } | Role::Tool(_) | Role::More { .. } | Role::Changed(_) => {
                Self { size: 13.0, line_height: 1.4, color: MUTED, ..body }
            }
            Role::Thinking => {
                Self { size: 13.5, line_height: 1.55, color: MUTED, ..body }
            }
            Role::File { .. } => {
                Self { size: 13.0, line_height: 1.4, ..body }
            }
            Role::Tidied => {
                Self { size: 12.5, line_height: 1.5, color: MUTED, ..body }
            }
            Role::Footer | Role::Buttons { .. } | Role::Continue => {
                Self { size: 12.0, line_height: 1.35, color: MUTED, ..body }
            }
            Role::Reply(Kind::Heading) => {
                Self { size: answer.size + 2.5, weight: 600.0, line_height: 1.35, ..answer }
            }
            Role::Reply(Kind::Quote) => Self { color: COLORS.soft, ..answer },
            Role::Reply(Kind::Cell(cell)) => {
                let weight = if cell.row == 0 { 600.0 } else { 400.0 };
                Self { size: answer.size - 0.5, weight, line_height: 1.45, ..answer }
            }
            Role::Reply(Kind::Code(_)) => {
                Self { family: MONO, size: 13.0, line_height: 1.5, color: CODE_TEXT, ..body }
            }
            Role::Output | Role::FileText | Role::Diff(_) => {
                Self { family: MONO, size: 12.5, line_height: 1.55, color: CODE_TEXT, ..body }
            }
            Role::Question => {
                Self { size: 14.5, weight: 500.0, line_height: 1.45, ..body }
            }
            Role::Reply(_) => answer,
            Role::Pictures(_) | Role::Seen(_) => body,
        }
    }

    pub(super) fn with(mut self, style: Style) -> Self {
        if style.has(Style::BOLD) {
            self.weight = 600.0;
        }
        self.italic = style.has(Style::ITALIC);
        if style.has(Style::CODE) {
            self.family = MONO;
            self.size *= 0.86;
        }
        if style.has(Style::KEYWORD) {
            self.color = Color::from_rgb_u8(0xc7, 0x9b, 0xf2);
        } else if style.has(Style::STRING) {
            self.color = Color::from_rgb_u8(0x9f, 0xce, 0x8a);
        } else if style.has(Style::COMMENT) {
            self.color = Color::from_rgb_u8(0x85, 0x83, 0x7b);
        } else if style.has(Style::NUMBER) {
            self.color = Color::from_rgb_u8(0xe8, 0xb0, 0x6c);
        }
        self
    }

    /// Above and below the baseline, for text that has no layout of its own.
    pub(super) fn metrics(&self) -> (f32, f32) {
        let (ascent, descent) = match self.family {
            MONO => MONO_METRICS,
            family if family == face().family => face().metrics,
            _ => answer_face().metrics,
        };
        (ascent * self.size, descent * self.size)
    }

    pub(super) fn run(&self, x: f32, y: f32, text: &str, color: Color) -> TextRun {
        TextRun {
            x,
            y,
            text: text.into(),
            family: self.family.into(),
            size: self.size,
            weight: self.weight as i32,
            italic: self.italic,
            color,
        }
    }
}

/// The rest is for signs that the font lacks, in the order in which Slint looks for them. Otherwise
/// a line could be drawn wider than it was measured here.
pub(super) fn family(name: &'static str) -> StyleProperty<'static, Style> {
    let families = vec![
        FontFamilyName::Named(Cow::Borrowed(name)),
        FontFamilyName::Generic(GenericFamily::SansSerif),
        FontFamilyName::Generic(GenericFamily::SystemUi),
    ];
    StyleProperty::FontFamily(FontFamily::List(Cow::Owned(families)))
}
