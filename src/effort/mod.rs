//! How long the model may think before it answers. A model says which of these steps it has.

mod offered;

use serde::{Deserialize, Serialize};

use crate::app::Shared;

pub use offered::Offered;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    /// Nothing is chosen yet, so it is what the model is meant for (`Offered::usual`). Not a level of its own.
    #[default]
    Usual,
    XHigh,
    High,
    Low,
    Off,
}

impl Effort {
    pub const ALL: [Self; 4] = [Self::XHigh, Self::High, Self::Low, Self::Off];

    pub fn is_usual(&self) -> bool {
        *self == Self::Usual
    }

    /// The name in the window. What the model reads is up to the engine.
    pub fn label(self) -> &'static str {
        match self {
            Self::XHigh => "xhigh",
            Self::Usual | Self::High => "high",
            Self::Low => "low",
            Self::Off => "off",
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Self::XHigh => "for the hardest questions",
            Self::Usual | Self::High => "thinks as long as it needs",
            Self::Low => "short thoughts",
            Self::Off => "answers right away",
        }
    }
}

/// Counts from the next message on; a reply that is being written keeps its effort.
pub fn set(app: &Shared, effort: Effort) {
    let app = &mut *app.borrow_mut();
    app.effort = effort;
    app.save_list();
}
