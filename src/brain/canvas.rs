//! Anti-aliased lines, dots and glows on an RGB pixel buffer.

use slint::Rgb8Pixel;

use super::color::{Rgb, background};

pub struct Surface<'a> {
    pub pixels: &'a mut [Rgb8Pixel],
    pub width: usize,
    pub height: usize,
}

impl Surface<'_> {
    /// Pixel rectangle around a shape, or `None` when it is outside the surface.
    pub fn clip(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Option<(usize, usize, usize, usize)> {
        // Casts instead of `floor` and `ceil`, which are slow calls on older CPU targets.
        let left = x0.max(0.0) as usize;
        let top = y0.max(0.0) as usize;
        let right = ((x1 + 1.0).max(0.0) as usize).min(self.width);
        let bottom = ((y1 + 1.0).max(0.0) as usize).min(self.height);
        (left < right && top < bottom).then_some((left, top, right, bottom))
    }

    pub fn line(&mut self, from: (f32, f32), to: (f32, f32), width: f32, color: Rgb) {
        let reach = width * 0.5 + 0.5;
        let Some((left, top, right, bottom)) = self.clip(
            from.0.min(to.0) - reach,
            from.1.min(to.1) - reach,
            from.0.max(to.0) + reach,
            from.1.max(to.1) + reach,
        ) else {
            return;
        };
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let inverse = 1.0 / (dx * dx + dy * dy).max(1e-6);
        // Sideways distance the stroke covers around its middle on one row of pixels.
        let slope = if dy.abs() > 1e-3 { dx / dy } else { 0.0 };
        let half = if dy.abs() > 1e-3 { reach * (1.0 + slope * slope).sqrt() + slope.abs() } else { f32::MAX };
        for y in top..bottom {
            let middle = from.0 + (y as f32 + 0.5 - from.1) * slope;
            let left = left.max((middle - half).max(0.0) as usize);
            let right = right.min((middle + half + 1.0).max(0.0) as usize);
            for x in left..right {
                let (px, py) = (x as f32 + 0.5 - from.0, y as f32 + 0.5 - from.1);
                let t = ((px * dx + py * dy) * inverse).clamp(0.0, 1.0);
                let (ex, ey) = (px - t * dx, py - t * dy);
                let coverage = reach - (ex * ex + ey * ey).sqrt();
                if coverage > 0.0 {
                    // Keeping the brighter value avoids bright beads where strokes join.
                    let pixel = &mut self.pixels[y * self.width + x];
                    let mixed = background().mix(color, coverage.min(1.0));
                    pixel.r = pixel.r.max(mixed.r);
                    pixel.g = pixel.g.max(mixed.g);
                    pixel.b = pixel.b.max(mixed.b);
                }
            }
        }
    }

    /// A disc that only brightens, so a fading dot never cuts a hole in the light around it.
    pub fn spark(&mut self, center: (f32, f32), radius: f32, color: Rgb) {
        self.shade(center, radius + 0.5, |pixel, distance| {
            let color = color.scale((radius + 0.5 - distance).min(1.0));
            pixel.r = pixel.r.max(color.r);
            pixel.g = pixel.g.max(color.g);
            pixel.b = pixel.b.max(color.b);
        });
    }

    pub fn ring(&mut self, center: (f32, f32), radius: f32, width: f32, color: Rgb) {
        self.shade(center, radius + width, |pixel, distance| {
            let coverage = width * 0.5 + 0.5 - (distance - radius).abs();
            if coverage > 0.0 {
                let mixed = Rgb::new(pixel.r, pixel.g, pixel.b).mix(color, coverage);
                *pixel = Rgb8Pixel::new(mixed.r, mixed.g, mixed.b);
            }
        });
    }

    pub fn fill(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: Rgb) {
        let round = |value: f32, limit: usize| (value.round().max(0.0) as usize).min(limit);
        let (left, right) = (round(x0, self.width), round(x1, self.width));
        for y in round(y0, self.height)..round(y1, self.height) {
            self.pixels[y * self.width + left..y * self.width + right]
                .fill(Rgb8Pixel::new(color.r, color.g, color.b));
        }
    }

    pub fn shade(&mut self, center: (f32, f32), radius: f32, mut f: impl FnMut(&mut Rgb8Pixel, f32)) {
        let Some((left, top, right, bottom)) = self.clip(
            center.0 - radius,
            center.1 - radius,
            center.0 + radius,
            center.1 + radius,
        ) else {
            return;
        };
        for y in top..bottom {
            for x in left..right {
                let (dx, dy) = (x as f32 + 0.5 - center.0, y as f32 + 0.5 - center.1);
                let distance = (dx * dx + dy * dy).sqrt();
                if distance < radius {
                    f(&mut self.pixels[y * self.width + x], distance);
                }
            }
        }
    }
}

/// Glows, collected at half size because they are soft anyway and cost a quarter there.
#[derive(Default)]
pub struct Light {
    /// Sixteenths of a colour step, so that weak glows still add up.
    sums: Vec<[u16; 3]>,
    pub width: usize,
    pub height: usize,
    /// Rows with any light in them.
    lit: std::ops::Range<usize>,
}

impl Light {
    pub fn clear(&mut self, width: usize, height: usize) {
        (self.width, self.height) = (width.div_ceil(2), height.div_ceil(2));
        self.sums.clear();
        self.sums.resize(self.width * self.height, [0; 3]);
        self.lit = self.height..0;
    }

    /// Light that fades out smoothly at `radius`, in full-size pixels.
    pub fn glow(&mut self, center: (f32, f32), radius: f32, color: Rgb, strength: f32) {
        let (x, y, radius) = (center.0 * 0.5, center.1 * 0.5, radius * 0.5);
        let range = |middle: f32, limit: usize| {
            let from = (middle - radius).floor().max(0.0) as usize;
            from..((middle + radius).ceil().max(0.0) as usize).min(limit)
        };
        let (columns, rows) = (range(x, self.width), range(y, self.height));
        if columns.is_empty() || rows.is_empty() {
            return;
        }
        self.lit = self.lit.start.min(rows.start)..self.lit.end.max(rows.end);
        let color = [color.r, color.g, color.b].map(|c| f32::from(c) * strength * 16.0);
        let inverse = 1.0 / (radius * radius);
        for row in rows {
            let dy = row as f32 + 0.5 - y;
            let line = &mut self.sums[row * self.width..][columns.clone()];
            for (sum, column) in line.iter_mut().zip(columns.start..) {
                let dx = column as f32 + 0.5 - x;
                let falloff = (1.0 - (dx * dx + dy * dy) * inverse).max(0.0).powi(4);
                for (sum, color) in sum.iter_mut().zip(color) {
                    *sum = sum.saturating_add((color * falloff) as u16);
                }
            }
        }
    }

    pub fn add_to(&self, surface: &mut Surface) {
        for row in self.lit.clone() {
            let light = &self.sums[row * self.width..][..self.width];
            for y in row * 2..(row * 2 + 2).min(surface.height) {
                let line = &mut surface.pixels[y * surface.width..][..surface.width];
                for (pair, sum) in line.chunks_mut(2).zip(light) {
                    if *sum == [0; 3] {
                        continue;
                    }
                    let [r, g, b] = sum.map(|sum| (sum >> 4).min(255) as u8);
                    for pixel in pair {
                        pixel.r = pixel.r.saturating_add(r);
                        pixel.g = pixel.g.saturating_add(g);
                        pixel.b = pixel.b.saturating_add(b);
                    }
                }
            }
        }
    }
}
