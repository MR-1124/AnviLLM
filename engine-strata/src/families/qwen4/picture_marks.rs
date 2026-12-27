//! Where a picture stands in the text.

use super::super::PictureMarks;

pub const MARKS: PictureMarks =
    PictureMarks { start: "<|vision_start|>", pad: "<|image_pad|>", end: "<|vision_end|>" };
