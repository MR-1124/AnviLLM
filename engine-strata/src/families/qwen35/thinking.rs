//! Its thoughts, and how long it can think: it only knows on and off.

use super::super::Thoughts;
use crate::ThinkEffort;

pub const EFFORTS: [ThinkEffort; 2] = [ThinkEffort::High, ThinkEffort::Off];

/// The hint must not contain the close tag, or it would end the thoughts.
pub const THOUGHTS: Thoughts = Thoughts {
    open: "<think>",
    close: "</think>",
    hint: "\n\n[Thinking budget is almost reached. Finish your plan, close the think block, and emit any answer or tool call with proper syntax outside thinking.]\n",
    limit: "\n</think>\n\n",
    stopped: "\n</think>\n\n",
};
