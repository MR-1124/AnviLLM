//! Its thoughts, and how long it can think.

use super::super::Thoughts;
use crate::ThinkEffort;

pub const EFFORTS: [ThinkEffort; 4] = [ThinkEffort::XHigh, ThinkEffort::High, ThinkEffort::Low, ThinkEffort::Off];

/// The hint must not contain the close tag or angle brackets: tokenizing with special parsing would
/// turn that into the real close token and end thinking instead of nudging. It must stay short enough to
/// leave room before the limit.
pub const THOUGHTS: Thoughts = Thoughts {
    open: "<think>",
    close: "</think>",
    hint: "\n\n[Thinking budget is almost reached. Finish your plan, close the think block, and emit any answer or tool call with proper syntax outside thinking.]\n",
    limit: "\n</think>\n",
    stopped: "\n</think>\n\n",
};

/// The words of its template.
pub fn word(effort: ThinkEffort) -> &'static str {
    match effort {
        ThinkEffort::Off => "off",
        ThinkEffort::Low => "low",
        ThinkEffort::High => "high",
        ThinkEffort::XHigh => "xhigh",
    }
}
