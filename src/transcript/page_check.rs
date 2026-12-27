//! The line that says what the hidden browser saw. A click shows the errors, or the picture.

use super::frame::picture_size;
use super::tools::{Mark, Part, Place, ToolLine};
use super::{Message, Role, Transcript};
use super::draw::Visible;
use crate::page_check::{Check, State};
use crate::pictures::Picture;
use crate::Thumb;

impl Transcript {
    pub(super) fn put_check(&mut self, index: &mut usize, number: usize, message: &Message, check: &Check) {
        let place = Place { message: number, call: 0, part: Part::Check };
        let has_details = !check.details.is_empty() || !message.pictures.is_empty();
        let open = has_details.then_some(self.toggled.contains(&place));
        let mark = match check.state {
            State::Looking => Mark::Working,
            State::Good => Mark::Done,
            State::Bad => Mark::Failed,
            State::Unknown => Mark::Left,
        };
        let line = ToolLine { place, mark, open, inside: false, file: false };
        self.put(index, number, Role::Tool(line), &check.label, Vec::new());
        if open != Some(true) {
            return;
        }
        if !check.details.is_empty() {
            self.put(index, number, Role::Output, &check.details, Vec::new());
        }
        if !message.pictures.is_empty() {
            self.put(index, number, Role::Seen(message.pictures.clone()), "", Vec::new());
        }
    }
}

/// The picture stands at the left, like everything else of an answer.
pub(super) fn push_seen(pictures: &[Picture], left: f32, y: f32, out: &mut Visible) {
    let mut x = left;
    for picture in pictures {
        let (w, h) = picture_size(picture);
        out.thumbs.push(Thumb { x, y, w, h, image: picture.small.clone(), name: picture.name.as_str().into() });
        x += w + 8.0;
    }
}
