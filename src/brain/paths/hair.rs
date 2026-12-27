//! Lines one pixel wide, for the many threads. A step along the longer side and two pixels in each
//! step is much less work than measuring the distance of every pixel around, as `line` does.

use slint::Rgb8Pixel;

use crate::brain::canvas::Surface;
use crate::brain::color::Rgb;

/// `color` is what the middle of the line adds to a black background.
pub(super) fn hair(surface: &mut Surface, from: (f32, f32), to: (f32, f32), color: Rgb) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0);
    let step = (dx / steps, dy / steps);
    let flat = dx.abs() > dy.abs();
    let (width, height) = (surface.width as i32, surface.height as i32);
    // Pixel middles lie at a half.
    let (mut x, mut y) = (from.0 - 0.5, from.1 - 0.5);
    for _ in 0..steps as usize {
        let (column, row) = (x as i32, y as i32);
        if x >= 0.0 && y >= 0.0 && column + 1 < width && row + 1 < height {
            let part = if flat { y - row as f32 } else { x - column as f32 };
            let far = (part * 256.0) as u32;
            let at = row as usize * surface.width + column as usize;
            let beside = at + if flat { surface.width } else { 1 };
            add(&mut surface.pixels[at], color, 256 - far);
            add(&mut surface.pixels[beside], color, far);
        }
        x += step.0;
        y += step.1;
    }
}

fn add(pixel: &mut Rgb8Pixel, color: Rgb, part: u32) {
    let more = |from: u8, color: u8| from.saturating_add((u32::from(color) * part >> 8) as u8);
    pixel.r = more(pixel.r, color.r);
    pixel.g = more(pixel.g, color.g);
    pixel.b = more(pixel.b, color.b);
}
