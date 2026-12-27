//! How far loading is, in one number for the window. Reading the file's tables comes first, then
//! the layers and the experts go to the card, and the start text (`start.rs`) is the last part.

use anvillm_engine_strata::LoadingStep as Step;

use crate::engine::Link;

/// Where the layers and the experts begin and end. The experts are most of the bytes.
const LAYERS: (f32, f32) = (0.05, 0.25);
const EXPERTS: (f32, f32) = (0.25, 0.9);

/// Tells the window about every step. `false` when the window has closed.
pub fn watch(link: &Link) -> impl Fn(Step) -> bool + 'static {
    let (loading, building) = (link.loading(), link.building());
    move |step| {
        building(step == Step::CardCode);
        loading(part(step))
    }
}

fn part(step: Step) -> f32 {
    let ((from, to), done, total) = match step {
        Step::CardCode => return 0.0,
        Step::Layers { done, total } => (LAYERS, done, total),
        Step::Experts { done, total } => (EXPERTS, done, total),
    };
    from + (to - from) * done as f32 / total.max(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_only_grows_and_leaves_room_for_the_start_text() {
        let steps = [
            Step::CardCode,
            Step::Layers { done: 0, total: 40 },
            Step::Layers { done: 39, total: 40 },
            Step::Experts { done: 0, total: 5_000 },
            Step::Experts { done: 2_500, total: 5_000 },
            Step::Experts { done: 4_992, total: 5_000 },
        ];
        let parts = steps.map(part);
        assert!(parts.windows(2).all(|two| two[0] < two[1]), "{parts:?}");
        assert!(parts[5] < 0.9);
        assert!(part(Step::Experts { done: 0, total: 0 }).is_finite());
    }
}
