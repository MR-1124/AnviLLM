//! The text size that the user picked.
//!
//! Everything in the window grows together, so no word ever outgrows its button. Slint measures in
//! units of its scale factor, and that is the screen's own factor times the user's.

use std::cell::Cell;

use slint::platform::WindowEvent;
use slint::winit_030::winit::dpi;
use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, LogicalSize, PhysicalSize};

use crate::AppWindow;

/// What Slint reads before it opens the window.
const VARIABLE: &str = "SLINT_SCALE_FACTOR";

/// Names as they are shown and saved.
const SIZES: [(&str, f32); 4] = [("Small", 1.0), ("Normal", 1.1), ("Large", 1.2), ("Extra large", 1.35)];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TextSize(usize);

impl Default for TextSize {
    fn default() -> Self {
        Self(1)
    }
}

impl TextSize {
    pub fn names() -> impl Iterator<Item = &'static str> {
        SIZES.iter().map(|(name, _)| *name)
    }

    pub fn named(name: &str) -> Option<Self> {
        SIZES.iter().position(|(known, _)| *known == name).map(Self)
    }

    pub fn name(self) -> &'static str {
        SIZES[self.0].0
    }

    fn factor(self) -> f32 {
        SIZES[self.0].1
    }
}

thread_local! {
    /// The factor of the screen, when it was told by hand.
    static FORCED: Cell<Option<f32>> = const { Cell::new(None) };
    static SCALE: Cell<f32> = const { Cell::new(1.0) };
}

/// Screen pixels for one of Slint's.
pub fn scale() -> f32 {
    SCALE.get()
}

/// Call it before the window is made, so that it opens in the right size at once. `screen` is the
/// factor of the screen that it will be on.
pub fn prepare(size: TextSize, screen: f32) {
    let forced = std::env::var(VARIABLE).ok().and_then(|text| text.parse().ok()).filter(|scale| *scale > 0.0);
    FORCED.set(forced);
    SCALE.set(forced.unwrap_or(screen) * size.factor());
    std::env::set_var(VARIABLE, scale().to_string());
}

/// For a new size, or a screen with another factor.
pub fn apply(ui: &AppWindow, size: TextSize) {
    let screen = ui.window().with_winit_window(|window| window.scale_factor() as f32);
    let Some(screen) = FORCED.get().or(screen) else {
        return;
    };
    let scale = screen * size.factor();
    SCALE.set(scale);
    if (ui.window().scale_factor() - scale).abs() < 0.001 {
        return;
    }
    let pixels = ui.window().size();
    ui.window().dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
    ui.window().dispatch_event(WindowEvent::Resized { size: pixels.to_logical(scale) });
    keep_everything_in_view(ui, pixels, scale);
}

/// The smallest window is larger with larger text.
fn keep_everything_in_view(ui: &AppWindow, now: PhysicalSize, scale: f32) {
    let least = LogicalSize::new(ui.get_least_width(), ui.get_least_height()).to_physical(scale);
    ui.window().with_winit_window(|window| {
        window.set_min_inner_size(Some(dpi::PhysicalSize::new(least.width, least.height)));
    });
    if (now.width < least.width || now.height < least.height) && !ui.window().is_minimized() {
        ui.window().set_size(PhysicalSize::new(now.width.max(least.width), now.height.max(least.height)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_found_by_name() {
        for name in TextSize::names() {
            assert_eq!(TextSize::named(name).unwrap().name(), name);
        }
        assert_eq!(TextSize::named("Huge"), None);
        assert_eq!(TextSize::default().name(), "Normal");
    }
}
