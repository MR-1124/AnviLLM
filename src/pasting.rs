//! A long pasted text becomes a small card in the message box instead of filling it. The model
//! still reads all of it, and a click on the card puts the text into the box.

use crate::app::Shared;
use crate::attaching::{self, Item};
use crate::files::File;
use crate::AppWindow;

/// About what the message box can show without scrolling.
const MOST_LINES: usize = 8;
const MOST_LETTERS: usize = 800;

/// Returns false when the text is short, or there is none, so it goes into the box as usual.
pub fn paste(ui: &AppWindow, app: &Shared) -> bool {
    let text = ui.invoke_clipboard_text().replace("\r\n", "\n");
    is_long(&text) && attaching::add_ready(ui, app, Item::File(card(text)))
}

/// The user wants to see or change the text.
pub fn unfold(ui: &AppWindow, app: &Shared, index: usize) {
    if let Some(text) = attaching::take_pasted(ui, app, index) {
        let written = ui.invoke_input_text();
        let before = if written.is_empty() { String::new() } else { format!("{written}\n") };
        ui.invoke_put_text((before + &text).into());
        ui.invoke_focus_input();
    }
}

fn is_long(text: &str) -> bool {
    text.trim().lines().count() > MOST_LINES || text.chars().count() > MOST_LETTERS
}

fn card(text: String) -> File {
    let name = match text.trim().lines().count() {
        1 => format!("Pasted · {} characters", text.chars().count()),
        lines => format!("Pasted · {lines} lines"),
    };
    File { name, text, pasted: true, ..File::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_long_texts_are_folded_and_none_is_cut() {
        assert!(!is_long("one\ntwo\n"));
        assert!(is_long(&"line\n".repeat(MOST_LINES + 1)));
        let long = card("å".repeat(60_000));
        assert_eq!(long.name, "Pasted · 60000 characters");
        assert!(long.for_model().contains(&"å".repeat(60_000)));
        assert_eq!(card("a\nb\n".to_owned()).name, "Pasted · 2 lines");
    }
}
