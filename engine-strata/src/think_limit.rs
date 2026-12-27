//! Keeps thinking from using up the whole reply: first a hint, later its end.

/// Soft nudge threshold, as a fraction of the effective reply budget.
pub const THINK_SOFT_FRACTION: f64 = 0.70;

/// Hard-close threshold, as a fraction of the effective reply budget.
pub const THINK_CAP_FRACTION: f64 = 0.80;

/// Below this effective budget the ~25-token soft hint would itself cross the 80% mark;
/// skip the nudge and let the hard cap handle it.
pub const THINK_SOFT_MIN_BUDGET: usize = 512;

/// Which thinking safeguard should fire, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinkBudgetAction {
    Nudge,
    Cap,
}

/// Which safeguard should fire at `generated` tokens of `effective_max`.
pub fn think_budget_action(
    generated: usize,
    effective_max: usize,
    nudged: bool,
    capped: bool,
    in_think: bool,
) -> Option<ThinkBudgetAction> {
    let cap = (effective_max as f64 * THINK_CAP_FRACTION) as usize;
    think_budget_action_with_cap(generated, effective_max, cap, nudged, capped, in_think)
}

/// As above, with the cap threshold given (so a small budget can leave room for the close).
pub fn think_budget_action_with_cap(
    generated: usize,
    effective_max: usize,
    cap: usize,
    nudged: bool,
    capped: bool,
    in_think: bool,
) -> Option<ThinkBudgetAction> {
    if !in_think || effective_max == 0 {
        return None;
    }
    let soft = (effective_max as f64 * THINK_SOFT_FRACTION) as usize;
    if effective_max >= THINK_SOFT_MIN_BUDGET && !nudged && generated >= soft {
        return Some(ThinkBudgetAction::Nudge);
    }
    if !capped && generated >= cap {
        return Some(ThinkBudgetAction::Cap);
    }
    None
}

/// Cap threshold that still leaves room for the injected close and at least one answer token.
pub fn think_cap_threshold(effective_max: usize, close_tokens: usize) -> usize {
    let cap = (effective_max as f64 * THINK_CAP_FRACTION) as usize;
    let reserve = close_tokens.saturating_add(1);
    cap.min(effective_max.saturating_sub(reserve))
}

/// Whether `haystack` ends with the id sequence `needle`.
pub fn ends_with_ids(haystack: &[u32], needle: &[u32]) -> bool {
    !needle.is_empty() && haystack.len() >= needle.len() && haystack[haystack.len() - needle.len()..] == *needle
}

/// Update the "in think" state from the ids emitted so far.
pub fn update_think_state(
    generated_ids: &[u32],
    think_open: &[u32],
    think_close: &[u32],
    in_think: &mut bool,
    thinking_seen: &mut bool,
) {
    if ends_with_ids(generated_ids, think_open) {
        *in_think = true;
        *thinking_seen = true;
    }
    if ends_with_ids(generated_ids, think_close) {
        *in_think = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(generated: usize, max: usize, nudged: bool, capped: bool, in_think: bool) -> Option<ThinkBudgetAction> {
        think_budget_action(generated, max, nudged, capped, in_think)
    }

    #[test]
    fn nudges_at_seventy_percent_once_then_caps_at_eighty() {
        assert_eq!(action(699, 1000, false, false, true), None);
        assert_eq!(action(700, 1000, false, false, true), Some(ThinkBudgetAction::Nudge));
        assert_eq!(action(700, 1000, true, false, true), None);
        assert_eq!(action(799, 1000, true, false, true), None);
        assert_eq!(action(800, 1000, true, false, true), Some(ThinkBudgetAction::Cap));
        assert_eq!(action(800, 1000, true, true, true), None);
        assert_eq!(action(999, 1000, true, true, true), None);
    }

    #[test]
    fn no_guard_outside_thinking_or_without_budget() {
        assert_eq!(action(800, 1000, false, false, false), None);
        assert_eq!(action(800, 0, false, false, true), None);
        assert_eq!(action(0, 2, false, false, true), None);
    }

    #[test]
    fn a_small_budget_skips_the_nudge_and_still_caps() {
        assert_eq!(action(399, 500, false, false, true), None);
        assert_eq!(action(400, 500, false, false, true), Some(ThinkBudgetAction::Cap));
        assert_eq!(action(511, 511, false, false, true), Some(ThinkBudgetAction::Cap));
        let cap = think_cap_threshold(10, 3);
        assert_eq!(cap, 6);
        assert_eq!(
            think_budget_action_with_cap(6, 10, cap, true, false, true),
            Some(ThinkBudgetAction::Cap)
        );
        assert_eq!(think_cap_threshold(600, 3), 480);
        assert_eq!(think_cap_threshold(20, 25), 0);
    }

    #[test]
    fn tracks_the_think_tags_at_the_end_of_the_ids() {
        let (open, close) = (vec![10, 11], vec![20]);
        let (mut in_think, mut seen) = (false, false);
        update_think_state(&[1, 10, 11], &open, &close, &mut in_think, &mut seen);
        assert!(in_think && seen);
        update_think_state(&[1, 10, 11, 2], &open, &close, &mut in_think, &mut seen);
        assert!(in_think);
        update_think_state(&[1, 10, 11, 2, 20], &open, &close, &mut in_think, &mut seen);
        assert!(!in_think && seen);
        assert!(ends_with_ids(&[5, 7, 8], &[7, 8]));
        assert!(!ends_with_ids(&[5, 7], &[7, 8]));
        assert!(!ends_with_ids(&[5], &[]));
    }
}
