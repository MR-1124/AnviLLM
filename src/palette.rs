//! The colours of the whole window: areas, texts and the one accent. The window (`Theme` in
//! `ui/widgets.slint`), the chat and the background of the brain all take them from here.
//! What the experts look like is in `brain/color.rs`.

use slint::Color;

use crate::Palette;

/// The set in use.
pub const COLORS: Palette = WARM;

/// Warm dark brown, cream text and a muted clay accent.
pub const WARM: Palette = Palette {
    window: hex(0x1d1714),
    sidebar: hex(0x16110f),
    raised: hex(0x28201b),
    line: hex(0x3b3029),
    focus: hex(0x5c4b40),
    text: hex(0xf3eadd),
    soft: hex(0xd5c8ba),
    muted: hex(0xa4968a),
    faint: hex(0x7b6c61),
    accent: hex(0x8c5a46),
    accent_hover: hex(0x9d6a55),
    accent_text: hex(0xcfa38e),
    on_accent: hex(0xf8efe7),
    badge: hex(0x4a3026),
    warning: hex(0x4b2c23),
    selection: hex(0x5d3f32),
    menu: hex(0x241c18),
    menu_line: hex(0x483b32),
    well: hex(0x130e0c),
    card: hex(0x15100d),
    bubble: hex(0x2d231e),
    inline_code: hex(0x30261f),
    code: hex(0xe2d6c8),
    added: hex(0x23301f),
    removed: hex(0x45231d),
    cloud: hex(0x9db6cc),
};

/// The grey of the first versions. It waits for theme settings.
#[allow(dead_code)]
pub const GREY: Palette = Palette {
    window: hex(0x252523),
    sidebar: hex(0x1e1e1c),
    raised: hex(0x302f2c),
    line: hex(0x3a3936),
    focus: hex(0x55534d),
    text: hex(0xf2f0e8),
    soft: hex(0xc9c7be),
    muted: hex(0x9d9b93),
    faint: hex(0x6f6d66),
    accent: hex(0x677e77),
    accent_hover: hex(0x768e87),
    accent_text: hex(0x9fb8b0),
    on_accent: hex(0xeef2ee),
    badge: hex(0x1d4a41),
    warning: hex(0x45332e),
    selection: hex(0x2a5c55),
    menu: hex(0x2b2a28),
    menu_line: hex(0x45433f),
    well: hex(0x171716),
    card: hex(0x1b1b1a),
    bubble: hex(0x33322f),
    inline_code: hex(0x343330),
    code: hex(0xdcdad2),
    added: hex(0x1d362a),
    removed: hex(0x432524),
    cloud: hex(0x9db6cc),
};

const fn hex(color: u32) -> Color {
    Color::from_argb_encoded(0xff00_0000 | color)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How bright a colour is, as the web's rules for readable text measure it.
    fn light(color: Color) -> f32 {
        let part = |value: u8| (f32::from(value) / 255.0).powf(2.2);
        0.2126 * part(color.red()) + 0.7152 * part(color.green()) + 0.0722 * part(color.blue())
    }

    fn contrast(text: Color, behind: Color) -> f32 {
        (light(text) + 0.05) / (light(behind) + 0.05)
    }

    #[test]
    fn every_set_can_be_read() {
        for set in [WARM, GREY] {
            for behind in [set.window, set.sidebar, set.raised, set.menu, set.well, set.card] {
                assert!(contrast(set.text, behind) > 10.0);
                assert!(contrast(set.soft, behind) > 7.0);
                assert!(contrast(set.muted, behind) > 4.5);
            }
            assert!(contrast(set.text, set.bubble) > 10.0);
            assert!(contrast(set.text, set.selection) > 6.0);
            assert!(contrast(set.code, set.added).min(contrast(set.code, set.removed)) > 7.0);
            assert!(contrast(set.accent_text, set.badge) > 4.0);
            assert!(contrast(set.on_accent, set.accent) > 3.5);
        }
    }
}
