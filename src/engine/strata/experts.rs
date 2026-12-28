//! Hands the experts that the model really used to the brain view.

use std::sync::Arc;

use anvillm_engine_strata::{ExpertPlace, Step};

use crate::experts::{ExpertBoard, ExpertUse, Place, Source, DOES_NOT_FIT, EXPERTS, LAYERS};

/// `shape`: the layers of the model, and the experts in each.
pub fn describe(board: &ExpertBoard, shape: (usize, usize)) {
    board.describe(source(shape));
}

fn source(shape: (usize, usize)) -> Source {
    if shape != (LAYERS, EXPERTS) {
        return Source { label: "Off", details: DOES_NOT_FIT, covered: [false; LAYERS], copies: false, fits: false };
    }
    Source {
        label: "Live",
        details: "The experts used for each step of the answer. Dark during prefill.",
        covered: [true; LAYERS],
        // This engine calculates missing experts on the processor.
        copies: false,
        fits: true,
    }
}

pub fn watcher<'m>(board: Arc<ExpertBoard>) -> impl FnMut(&mut (dyn anvillm_engine_strata::Runner + 'm), Step) {
    // The numbers of its experts would light up the wrong places.
    let fits = board.source().fits;
    let wanted = board.clone();
    anvillm_engine_strata::watcher(
        move || fits && wanted.requested(),
        move |step| board.report(step.iter().filter_map(convert).collect()),
    )
}

/// `None` for what the brain has no place for.
fn convert(used: &anvillm_engine_strata::ExpertUse) -> Option<ExpertUse> {
    Some(ExpertUse {
        weight: used.weight,
        layer: u8::try_from(used.layer).ok().filter(|&layer| usize::from(layer) < LAYERS)?,
        expert: u8::try_from(used.expert).ok()?,
        place: match used.place {
            ExpertPlace::Gpu => Place::Gpu,
            ExpertPlace::Cpu => Place::Cpu,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_of_another_size_does_not_light_up_the_brain() {
        assert!(source((LAYERS, EXPERTS)).fits);
        for shape in [(48, 128), (40, 64), (36, 0)] {
            let source = source(shape);
            assert!(!source.fits && !source.covered.contains(&true), "{shape:?}");
        }
    }
}
