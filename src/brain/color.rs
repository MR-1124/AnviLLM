//! Colours of the brain view.

use crate::experts::Place;
use crate::palette;

/// Behind the brain, the same as in the panel around it.
pub fn background() -> Rgb {
    let color = palette::COLORS.well;
    Rgb::new(color.red(), color.green(), color.blue())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let blend = |a: u8, b: u8| -> u8 {
            let value = a as f32 + (b as f32 - a as f32) * t;
            (value + 0.5) as u8
        };
        Self::new(
            blend(self.r, other.r),
            blend(self.g, other.g),
            blend(self.b, other.b),
        )
    }

    pub fn scale(self, factor: f32) -> Self {
        let factor = factor.clamp(0.0, 4.0);
        Self::new(
            (self.r as f32 * factor + 0.5) as u8,
            (self.g as f32 * factor + 0.5) as u8,
            (self.b as f32 * factor + 0.5) as u8,
        )
    }
}

/// The colours that carry a meaning. Everything that shows one of them takes it from here, also
/// the words below the picture.
pub struct Colors {
    /// An expert that was already on the graphics card, one that was copied there, and one that
    /// ran on the processor.
    pub on_gpu: Rgb,
    pub copied: Rgb,
    pub on_cpu: Rgb,
    /// The outline while the model is at work, and the name of what it does.
    pub reading: Rgb,
    pub thinking: Rgb,
    pub code: Rgb,
    pub writing: Rgb,
}

const BLUE: Rgb = Rgb::new(120, 170, 255);

/// "Blue and pale white", picked by the user.
pub const COLORS: Colors = Colors {
    on_gpu: Rgb::new(98, 150, 232),
    copied: Rgb::new(226, 224, 214),
    on_cpu: Rgb::new(150, 135, 190),
    reading: BLUE,
    thinking: BLUE,
    code: BLUE,
    writing: BLUE,
};

/// Faint dot for an expert at rest.
pub(super) const RESTING: Rgb = Rgb::new(40, 84, 77);
/// Dot in a layer the feed knows nothing about.
pub(super) const NOT_RECORDED: Rgb = Rgb::new(92, 90, 86);

/// How an expert's flash is coloured.
pub fn place_color(place: Place) -> Rgb {
    match place {
        Place::Gpu => COLORS.on_gpu,
        Place::Copied => COLORS.copied,
        Place::Cpu => COLORS.on_cpu,
    }
}

impl From<Rgb> for slint::Color {
    fn from(color: Rgb) -> Self {
        Self::from_rgb_u8(color.r, color.g, color.b)
    }
}

impl From<Rgb> for slint::Rgb8Pixel {
    fn from(color: Rgb) -> Self {
        Self::new(color.r, color.g, color.b)
    }
}
