//! The logo in the sidebar, and the icon of the window. On Windows that one is in `icon.rs`.

use slint::Image;

use crate::pictures::small_image;

/// The anvil and the name, 62 x 9 pixels.
pub fn name() -> Image {
    small_image(include_bytes!("../assets/logo/name.png")).expect("the picture is part of the program")
}

#[cfg(not(windows))]
pub fn window_icon() -> Image {
    small_image(include_bytes!("../assets/logo/icon-48.png")).expect("the picture is part of the program")
}
