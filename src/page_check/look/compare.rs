//! What can be said about the pictures without a model.

use image::RgbaImage;

/// Differences below this can't be seen.
const SEEN: u8 = 12;
/// Parts of a picture: so little is a blinking cursor, and so much of one colour is an empty page
/// with perhaps a line of text.
const MOVES: f32 = 0.0005;
const EMPTY: f32 = 0.993;

pub fn open(png: &[u8]) -> Option<RgbaImage> {
    Some(image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?.into_rgba8())
}

pub fn moves(before: &RgbaImage, after: &RgbaImage) -> bool {
    let other = before.pixels().zip(after.pixels()).filter(|(one, other)| differ(&one.0, &other.0)).count();
    before.dimensions() != after.dimensions() || part(other, after) > MOVES
}

/// Nearly the whole picture has the colour of the most usual pixel.
pub fn is_empty(picture: &RgbaImage) -> bool {
    let mut colours = std::collections::HashMap::new();
    for pixel in picture.pixels() {
        *colours.entry(pixel.0).or_insert(0usize) += 1;
    }
    let Some((usual, _)) = colours.iter().max_by_key(|(_, count)| **count) else { return true };
    let same: usize = colours.iter().filter(|(colour, _)| !differ(usual, colour)).map(|(_, count)| count).sum();
    part(same, picture) > EMPTY
}

fn differ(one: &[u8; 4], other: &[u8; 4]) -> bool {
    one.iter().zip(other).any(|(one, other)| one.abs_diff(*other) > SEEN)
}

fn part(count: usize, picture: &RgbaImage) -> f32 {
    count as f32 / picture.pixels().len().max(1) as f32
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    #[test]
    fn an_empty_page_and_a_moving_one_are_told_apart() {
        let black = RgbaImage::from_pixel(100, 50, Rgba([0, 0, 0, 255]));
        let mut ball = black.clone();
        for (x, y) in (0..20).flat_map(|x| (0..20).map(move |y| (x, y))) {
            ball.put_pixel(x, y, Rgba([200, 90, 0, 255]));
        }
        assert!(is_empty(&black) && !is_empty(&ball));
        assert!(moves(&black, &ball) && !moves(&ball, &ball.clone()));
    }
}
