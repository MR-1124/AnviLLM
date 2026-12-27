//! Files and long pasted texts that the user added: a card above the bubble. A click opens the text
//! below it, as the model got it.

use super::draw::Visible;
use super::look::{CARD, CARD_BORDER, MUTED};
use super::tools::{Part, Place};
use super::{Block, Role, Transcript};
use crate::files::File;
use crate::{Chip, Panel, Shape};

/// So many lines of a long text show at first.
const FIRST: usize = 40;
/// Hiding fewer lines than this is not worth a click.
const WORTH_HIDING: usize = 10;
/// Room for the arrow behind the name.
const ARROW: f32 = 16.0;

/// Between the end of the name and the right edge.
pub(super) fn after_name(open: Option<bool>) -> f32 {
    if open.is_some() { 14.0 + ARROW } else { 14.0 }
}

impl Transcript {
    pub(super) fn put_files(&mut self, index: &mut usize, message: usize, files: &[File]) {
        for (at, file) in files.iter().enumerate() {
            let place = |part| Place { message, call: at, part };
            let card = place(Part::File);
            let open = (!file.text.trim().is_empty()).then(|| self.toggled.contains(&card));
            self.put(index, message, Role::File { place: card, open }, &file.label(), Vec::new());
            if open != Some(true) {
                continue;
            }
            let lines: Vec<_> = file.text.lines().collect();
            if lines.len() < FIRST + WORTH_HIDING {
                self.put(index, message, Role::FileText, &lines.join("\n"), Vec::new());
                continue;
            }
            let place = place(Part::WholeFile);
            let whole = self.toggled.contains(&place);
            let shown = if whole { lines.len() } else { FIRST };
            self.put(index, message, Role::FileText, &lines[..shown].join("\n"), Vec::new());
            let label = match whole {
                true => format!("Show only the first {FIRST} lines"),
                false => format!("Show all {} lines · {} are hidden", lines.len(), lines.len() - FIRST),
            };
            self.put(index, message, Role::More { place, open: whole }, &label, Vec::new());
        }
    }
}

impl Block {
    pub(super) fn push_file(&self, open: Option<bool>, index: usize, out: &mut Visible) {
        let (x, w) = (self.text_at.0 - 34.0, self.text_size.0 + 34.0 + after_name(open));
        let (y, h) = (self.y, self.height);
        out.panels.push(Panel { x, y, w, h, radius: 10.0, fill: CARD, border: CARD_BORDER });
        out.shapes.push(Shape {
            x: x + 12.0,
            y: y + (h - 14.0) * 0.5,
            commands: "M 4 2 L 9.5 2 L 12.5 5 L 12.5 14 L 4 14 Z M 9.5 2 L 9.5 5 L 12.5 5".into(),
            color: MUTED,
        });
        if let Some(open) = open {
            let icon = if open { 4 } else { 3 };
            out.chips.push(Chip { x, y, w, h, icon, label: "".into(), block: index as i32, button: 0, style: 0 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Action, Message};
    use super::*;

    fn click(transcript: &mut Transcript, chat: &[Message], block: usize) {
        let Some(Action::Fold(place)) = transcript.action(block, 0) else { panic!("nothing to open") };
        transcript.fold(place);
        transcript.update(chat, false);
    }

    fn texts(transcript: &Transcript) -> Vec<&str> {
        transcript.blocks.iter().map(|block| block.text.as_str()).collect()
    }

    fn chat(text: &str) -> Vec<Message> {
        let file = File { name: "Pasted".into(), text: text.into(), pasted: true, ..File::default() };
        vec![Message { files: vec![file], ..Message::user("look") }]
    }

    #[test]
    fn a_click_opens_the_text_and_another_closes_it() {
        let chat = chat("one\ntwo");
        let mut transcript = Transcript::new(parley::FontContext::new());
        transcript.update(&chat, false);
        assert_eq!(texts(&transcript), ["Pasted", "look"]);
        click(&mut transcript, &chat, 0);
        assert_eq!(texts(&transcript), ["Pasted", "one\ntwo", "look"]);
        assert!(transcript.visible(0.0, 600.0).chips.iter().any(|chip| chip.block == 0 && chip.icon == 4));
        click(&mut transcript, &chat, 0);
        assert_eq!(texts(&transcript), ["Pasted", "look"]);
    }

    #[test]
    fn a_long_text_starts_with_its_first_lines() {
        let long: Vec<_> = (1..=300).map(|line| format!("line {line}")).collect();
        let chat = chat(&long.join("\n"));
        let mut transcript = Transcript::new(parley::FontContext::new());
        transcript.update(&chat, false);
        click(&mut transcript, &chat, 0);
        assert_eq!(texts(&transcript)[1].lines().count(), FIRST);
        assert_eq!(texts(&transcript)[2], "Show all 300 lines · 260 are hidden");
        click(&mut transcript, &chat, 2);
        assert_eq!(texts(&transcript)[1].lines().count(), 300);
    }

    #[test]
    fn an_empty_file_has_nothing_to_open() {
        let mut transcript = Transcript::new(parley::FontContext::new());
        transcript.update(&chat(" \n"), false);
        assert!(transcript.visible(0.0, 600.0).chips.iter().all(|chip| chip.block != 0));
    }
}
