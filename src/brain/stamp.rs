//! Small dots of one size, drawn from a table. The brain has more than twenty thousand of them
//! in every frame, so working out each edge again would cost more than everything else.

use super::canvas::Surface;
use super::color::Rgb;

/// Places inside a pixel, in each direction, that get their own picture.
const PARTS: usize = 4;

pub struct Stamp {
    /// Pixels per side of one picture.
    size: usize,
    /// From the middle of the dot to the first pixel of its picture.
    reach: f32,
    /// How much of each pixel is covered, in 256ths, for every place inside a pixel.
    covered: Vec<u16>,
}

impl Stamp {
    pub fn new(radius: f32) -> Self {
        let reach = radius + 0.5;
        let size = (2.0 * reach).ceil() as usize + 1;
        let mut covered = Vec::with_capacity(PARTS * PARTS * size * size);
        for part in 0..PARTS * PARTS {
            // The middle of the dot, seen from the first pixel of the picture.
            let middle = |part: usize| reach + (part as f32 + 0.5) / PARTS as f32;
            let (x, y) = (middle(part % PARTS), middle(part / PARTS));
            for at in 0..size * size {
                let (dx, dy) = ((at % size) as f32 + 0.5 - x, (at / size) as f32 + 0.5 - y);
                let cover = (reach - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                covered.push((cover * 256.0) as u16);
            }
        }
        Self { size, reach, covered }
    }

    pub fn draw(&self, surface: &mut Surface, center: (f32, f32), color: Rgb) {
        let (x, y) = (center.0 - self.reach, center.1 - self.reach);
        let (left, top) = (x as usize, y as usize);
        // Dots that touch the edge of the picture are left out. The brain never gets there.
        if x < 0.0 || y < 0.0 || left + self.size > surface.width || top + self.size > surface.height
        {
            return;
        }
        let part = |value: f32| (value.fract() * PARTS as f32) as usize;
        let count = self.size * self.size;
        let picture = &self.covered[(part(y) * PARTS + part(x)) * count..][..count];
        for (row, covered) in picture.chunks_exact(self.size).enumerate() {
            let line = &mut surface.pixels[(top + row) * surface.width + left..][..self.size];
            for (pixel, &cover) in line.iter_mut().zip(covered) {
                let mix = |from: u8, to: u8| {
                    ((u32::from(from) * u32::from(256 - cover) + u32::from(to) * u32::from(cover))
                        >> 8) as u8
                };
                pixel.r = mix(pixel.r, color.r);
                pixel.g = mix(pixel.g, color.g);
                pixel.b = mix(pixel.b, color.b);
            }
        }
    }
}
