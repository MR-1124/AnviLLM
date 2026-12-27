//! Opens the window in the middle of the free part of the screen, above the taskbar.
//!
//! Windows would only pick a corner, and a window near the size of the screen then ends up
//! below the taskbar.

use slint::{ComponentHandle, PhysicalPosition, PhysicalSize};

use crate::AppWindow;

/// The size in `ui/app.slint`, for a screen at 100 %.
const PREFERRED: (f32, f32) = (1120.0, 760.0);
/// Free space that stays around the window on a small screen.
const MARGIN: i32 = 12;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Area {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "user32")]
extern "system" {
    fn SystemParametersInfoW(action: u32, number: u32, area: *mut Area, change: u32) -> i32;
    fn GetDpiForSystem() -> u32;
}

const SPI_GETWORKAREA: u32 = 0x30;

/// The factor of the main screen, where the window opens.
pub fn scale() -> f32 {
    // SAFETY: It only answers with a number.
    match unsafe { GetDpiForSystem() } {
        0 => 1.0,
        dpi => dpi as f32 / 96.0,
    }
}

pub fn center(ui: &AppWindow) {
    let mut area = Area::default();
    // SAFETY: Windows writes one rectangle to `area`, which lives until the call returns.
    let known = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area, 0) != 0 };
    if !known {
        return;
    }
    let (x, y, width, height) = fit(area, scale());
    ui.window().set_size(PhysicalSize::new(width as u32, height as u32));
    ui.window().set_position(PhysicalPosition::new(x, y));
}

/// Left, top, width and height in screen pixels.
fn fit(area: Area, scale: f32) -> (i32, i32, i32, i32) {
    let side = |from: i32, to: i32, wanted: f32| {
        let length = ((wanted * scale).round() as i32).min(to - from - 2 * MARGIN).max(1);
        (from + (to - from - length) / 2, length)
    };
    let (x, width) = side(area.left, area.right, PREFERRED.0);
    let (y, height) = side(area.top, area.bottom, PREFERRED.1);
    (x, y, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_above_the_taskbar() {
        // A 1920 by 1080 laptop at 100, 125 and 150 %, where the last one has to shrink.
        for scale in [1.0, 1.25, 1.5] {
            let area = Area { left: 0, top: 0, right: 1920, bottom: 1080 - (48.0 * scale) as i32 };
            let (x, y, width, height) = fit(area, scale);
            assert!(x >= MARGIN && x + width <= area.right - MARGIN);
            assert!(y >= MARGIN && y + height <= area.bottom - MARGIN);
        }
    }
}
