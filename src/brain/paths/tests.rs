use super::route::{Finder, HOP};
use super::*;
use crate::brain::{BrainState, Phase};
use crate::experts::{ExpertBoard, Place, RecordedExperts, EXPERTS, LAYERS, RECORDING};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn brain() -> (BrainState, Arc<ExpertBoard>, RecordedExperts) {
    let recording = RecordedExperts::new(RECORDING).unwrap();
    let experts = Arc::new(ExpertBoard::default());
    experts.describe(recording.source());
    let mut brain = BrainState::new(experts.clone());
    brain.toggle();
    (brain, experts, recording)
}

#[test]
fn a_path_goes_through_used_experts_from_the_first_layers_to_the_last() {
    let (brain, _, mut recording) = brain();
    let step = recording.next_step();
    let mut finder = Finder::default();
    finder.read(&step, &brain.neurons);
    let (first, second) = (finder.strongest().unwrap(), finder.strongest().unwrap());
    assert_ne!(first, second);
    for path in [first, second] {
        assert_eq!(path.len(), LAYERS / HOP);
        for (group, id) in path.into_iter().enumerate() {
            assert_eq!(id / EXPERTS / HOP, group);
            assert!(step.iter().any(|used| {
                usize::from(used.layer) * EXPERTS + usize::from(used.expert) == id
            }));
        }
    }
}

#[test]
fn weight_decides_between_neighbours() {
    let (brain, _, _) = brain();
    // In each layer the same two experts, and all the weight on the second.
    let step: Vec<_> = (0..LAYERS as u8)
        .flat_map(|layer| [(0, 1), (1, 255)].map(|(expert, weight)| ExpertUse { layer, expert, place: Place::Gpu, weight }))
        .collect();
    let mut finder = Finder::default();
    finder.read(&step, &brain.neurons);
    let strong = finder.strongest().unwrap().iter().filter(|&&id| id % EXPERTS == 1).count();
    assert!(strong > LAYERS / HOP / 2, "{strong}");
}

#[test]
fn nothing_lights_up_without_a_step() {
    let (mut brain, experts, mut recording) = brain();
    let start = Instant::now();
    brain.update(start, Phase::Output, 0.0);
    assert!(!brain.is_glowing());
    experts.report(recording.next_step());
    brain.update(start, Phase::Output, 0.0);
    assert!(brain.paths.as_ref().unwrap().is_moving());
    brain.update(start + Duration::from_secs(3), Phase::Output, 0.0);
    assert!(!brain.is_glowing());
    brain.toggle();
    assert!(brain.paths.is_none());
}

#[test]
fn can_be_switched_while_the_brain_is_open_and_stays_that_way() {
    let (mut brain, _, _) = brain();
    brain.show_paths(false);
    assert!(brain.paths.is_none());
    brain.toggle();
    brain.toggle();
    assert!(brain.visible() && brain.paths.is_none());
    brain.show_paths(true);
    assert!(brain.paths.is_some());
    brain.toggle();
    brain.show_paths(true);
    assert!(brain.paths.is_none(), "a closed brain holds nothing");
}

#[test]
fn a_step_with_missing_layers_has_no_path() {
    let (brain, _, _) = brain();
    let mut finder = Finder::default();
    finder.read(&[ExpertUse { layer: 0, expert: 0, place: Place::Gpu, weight: 9 }], &brain.neurons);
    assert!(finder.strongest().is_none());
}
