//! "Open" beside a page, picture or text that the model has made. As quiet as the line itself, and
//! within its height.

use super::draw::Visible;
use super::tools::ToolLine;
use super::Block;
use crate::Chip;

/// The number of the button. The line itself is 0.
pub(super) const OPEN: i32 = 1;

impl Block {
    pub(super) fn push_open(&self, line: &ToolLine, index: usize, left: f32, out: &mut Visible) {
        // The line can be unfolded, and its arrow stands between the words and this button.
        let arrow = if line.open.is_some() { 30.0 } else { 4.0 };
        out.chips.push(Chip {
            x: left + line.inset() + self.text_size.0 + arrow,
            y: self.y - 2.0,
            w: 46.0,
            h: self.height + 4.0,
            icon: 2,
            label: "Open".into(),
            block: index as i32,
            button: OPEN,
            style: 0,
        });
    }
}
