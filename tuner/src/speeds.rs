//! What one measurement gives.

use serde_json::{json, Value};

/// In tokens per second.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Speeds {
    pub prefill: f64,
    pub decode: f64,
}

impl Speeds {
    pub fn to_json(self) -> Value {
        json!({ "prefill": self.prefill, "decode": self.decode })
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        let part = |name| value.get(name)?.as_f64().filter(|speed| speed.is_finite() && *speed > 0.0);
        Some(Self { prefill: part("prefill")?, decode: part("decode")? })
    }

    pub fn middle(all: &[Self]) -> Self {
        let mean = |part: fn(&Self) -> f64| all.iter().map(part).sum::<f64>() / all.len().max(1) as f64;
        Self { prefill: mean(|speeds| speeds.prefill), decode: mean(|speeds| speeds.decode) }
    }
}
