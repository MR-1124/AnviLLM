//! What the model is doing, and how the brain shows it.

use super::color::{Rgb, COLORS};

/// What the model is doing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Idle,
    Prefill,
    Think,
    Code,
    Output,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Prefill => "Reading",
            Self::Think => "Thinking",
            Self::Code => "Writing code",
            Self::Output => "Writing",
        }
    }

    /// Radians per second.
    pub fn spin_speed(self) -> f32 {
        match self {
            Self::Idle => 0.055,
            Self::Prefill => 0.62,
            Self::Think | Self::Code | Self::Output => 0.42,
        }
    }

    pub fn color(self) -> Rgb {
        match self {
            Self::Idle => Rgb::new(157, 155, 147),
            Self::Prefill => COLORS.reading,
            Self::Think => COLORS.thinking,
            Self::Code => COLORS.code,
            Self::Output => COLORS.writing,
        }
    }
}
