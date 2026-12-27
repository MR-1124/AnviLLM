//! How long the model may think before it answers. A model says which of these steps it has.

mod offered;

use serde::{Deserialize, Serialize};

use crate::app::Shared;

pub use offered::Offered;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    XHigh,
    #[default]
    High,
    Low,
    Off,
}

impl Effort {
    pub const ALL: [Self; 4] = [Self::XHigh, Self::High, Self::Low, Self::Off];

    /// The name in the window. What the model reads is up to the engine.
    pub fn label(self) -> &'static str {
        match self {
            Self::XHigh => "xhigh",
            Self::High => "high",
            Self::Low => "low",
            Self::Off => "off",
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Self::XHigh => "for the hardest questions",
            Self::High => "thinks as long as it needs",
            Self::Low => "short thoughts",
            Self::Off => "answers at once",
        }
    }
}

/// Counts from the next message on; a reply that is being written keeps its effort.
pub fn set(app: &Shared, effort: Effort) {
    let app = &mut *app.borrow_mut();
    app.effort = effort;
    app.save_list();
}
