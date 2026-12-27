//! From the brain's own space to the pixels of the picture.

use super::geometry::CANVAS_CENTER;

/// Logical width and height that must fit in the panel at every rotation.
const FIT_WIDTH: f64 = 76.0;
const FIT_HEIGHT: f64 = 74.0;
const VERTICAL_CENTER: f64 = 51.0;

/// Maps the logical brain space to pixels.
pub(super) struct View {
    pub(super) unit: f64,
    center: (f64, f64),
}

impl View {
    pub(super) fn new(width: usize, height: usize) -> Self {
        Self {
            unit: (width as f64 / FIT_WIDTH).min(height as f64 / FIT_HEIGHT),
            center: (width as f64 * 0.5, height as f64 * 0.5),
        }
    }

    pub(super) fn at(&self, x: f64, y: f64) -> (f32, f32) {
        (
            (self.center.0 + (x - CANVAS_CENTER) * self.unit) as f32,
            (self.center.1 - (y - VERTICAL_CENTER) * self.unit) as f32,
        )
    }
}
