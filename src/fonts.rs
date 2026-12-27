//! The fonts of the window. Text is in Segoe UI unless the user picks another one: every Windows
//! has it, and Claude Code uses it there too. The others are in the program and are only read when
//! they are picked. Slint stops the program when it is asked for a font that isn't there, so a
//! font is always looked up or handed over first.

use std::cell::Cell;
use std::sync::Arc;

use parley::fontique::{Blob, Collection};
use parley::FontContext;

/// A font for text, and how the chat uses it.
#[derive(PartialEq, Debug)]
pub struct Face {
    pub family: &'static str,
    pub size: f32,
    pub line_height: f32,
    /// Above and below the baseline, for a size of 1.
    pub metrics: (f32, f32),
}

const SEGOE: Face = Face { family: "Segoe UI", size: 15.0, line_height: 1.4, metrics: (1.079, 0.251) };
/// Sizes differ so that small letters are equally tall in all fonts.
const INTER: Face = Face { family: "LC Sans", size: 14.0, line_height: 1.5, metrics: (0.969, 0.242) };
const GEIST: Face = Face { family: "LC Geist", size: 14.5, line_height: 1.45, metrics: (1.005, 0.295) };
const SERIF: Face = Face { family: "LC Serif", size: 16.0, line_height: 1.4, metrics: (1.036, 0.335) };

pub const MONO: &str = "LC Mono";
pub const MONO_METRICS: (f32, f32) = (1.02, 0.3);
const MONO_FILES: &[&[u8]] = &[include_bytes!("../fonts/mono-400.ttf")];

/// What the user can pick.
pub struct Font {
    /// As it is shown and saved.
    pub name: &'static str,
    face: &'static Face,
    /// Empty when it comes from Windows.
    files: &'static [&'static [u8]],
    /// Only for what the model writes. Everything else keeps the usual font.
    only_answers: bool,
}

pub static FONTS: [Font; 4] = [
    Font { name: "Segoe UI", face: &SEGOE, files: &[], only_answers: false },
    Font {
        name: "Inter",
        face: &INTER,
        files: &[
            include_bytes!("../fonts/sans-400.ttf"),
            include_bytes!("../fonts/sans-500.ttf"),
            include_bytes!("../fonts/sans-600.ttf"),
        ],
        only_answers: false,
    },
    Font {
        name: "Geist",
        face: &GEIST,
        files: &[
            include_bytes!("../fonts/geist-400.ttf"),
            include_bytes!("../fonts/geist-500.ttf"),
            include_bytes!("../fonts/geist-600.ttf"),
        ],
        only_answers: false,
    },
    Font {
        name: "Source Serif",
        face: &SERIF,
        files: &[include_bytes!("../fonts/serif-400.ttf"), include_bytes!("../fonts/serif-600.ttf")],
        only_answers: true,
    },
];

thread_local! {
    static PICKED: Cell<&'static Font> = const { Cell::new(&FONTS[1]) };
    static INTERFACE: Cell<&'static Face> = const { Cell::new(&INTER) };
}

/// The font for buttons, notes, and what the user writes.
pub fn face() -> &'static Face {
    INTERFACE.get()
}

/// The font for answers.
pub fn answer_face() -> &'static Face {
    PICKED.get().face
}

pub fn picked() -> &'static Font {
    PICKED.get()
}

impl Font {
    pub fn named(name: &str) -> Option<&'static Font> {
        FONTS.iter().find(|font| font.name == name)
    }

    /// Whether this computer can show it.
    pub fn is_here(&self) -> bool {
        !self.files.is_empty() || slint::fontique_012::shared_collection().family_id(self.face.family).is_some()
    }

    fn hand_over(&self, collection: &mut Collection) {
        if collection.family_id(self.face.family).is_none() {
            register(self.files, collection);
        }
    }
}

fn register(files: &[&'static [u8]], collection: &mut Collection) {
    for file in files {
        collection.register_fonts(Blob::new(Arc::new(*file)), None);
    }
}

/// Take `font` from now on, or the usual one when there is none or it isn't here.
pub fn pick(font: Option<&'static Font>) {
    let mut collection = slint::fontique_012::shared_collection();
    let usual = FONTS.iter().find(|font| font.is_here()).unwrap_or(&FONTS[1]);
    let font = font.filter(|font| font.is_here()).unwrap_or(usual);
    let interface = if font.only_answers { usual } else { font };
    font.hand_over(&mut collection);
    interface.hand_over(&mut collection);
    PICKED.set(font);
    INTERFACE.set(interface.face);
}

/// The fonts for the chat, which shares them with Slint. Call it before the window opens.
pub fn load() -> FontContext {
    let mut collection = slint::fontique_012::shared_collection();
    register(MONO_FILES, &mut collection);
    pick(None);
    FontContext { collection, ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_font_in_the_program_can_be_read() {
        let mut collection = Collection::default();
        register(MONO_FILES, &mut collection);
        assert!(collection.family_id(MONO).is_some());
        for font in FONTS.iter().filter(|font| !font.files.is_empty()) {
            register(font.files, &mut collection);
            let family = collection.family_by_name(font.face.family).unwrap();
            assert_eq!(family.fonts().len(), font.files.len());
        }
        assert!(Font::named("Comic Sans").is_none());
    }
}
