use super::geometry::Projection;
use super::*;
use crate::experts::{RecordedExperts, RECORDING};
use outline::Hull;

mod outline;

#[test]
fn only_used_experts_glow() {
    let mut recording = RecordedExperts::new(RECORDING).unwrap();
    let experts = Arc::new(ExpertBoard::default());
    let mut brain = BrainState::new(experts.clone());
    brain.toggle();
    // The model is loaded while the panel is open.
    experts.describe(recording.source());
    let start = Instant::now();
    brain.update(start, Phase::Idle, 0.0);
    assert!(!brain.is_glowing());

    assert!(brain.covers(0));
    experts.report(recording.next_step());
    brain.update(start, Phase::Output, 0.0);
    let glowing = brain.neurons.iter().filter(|n| n.uses == 1).count();
    assert_eq!(glowing, brain.last_count());
    assert!(brain.is_glowing());

    brain.toggle();
    assert!(brain.neurons.is_empty());
}

/// Not a check: prints what the panel costs. Run with
/// `cargo test --release cost -- --ignored --nocapture`.
#[test]
#[ignore]
fn cost_of_the_panel() {
    use std::time::Duration;
    let millis = |start: Instant| start.elapsed().as_secs_f64() * 1e3;
    let sizes = [(415, 564), (623, 846), (1100, 560), (1900, 850)];
    for ((width, height), paths) in sizes.into_iter().flat_map(|size| [(size, false), (size, true)]) {
        let mut recording = RecordedExperts::new(RECORDING).unwrap();
        let experts = Arc::new(ExpertBoard::default());
        experts.describe(recording.source());
        let mut brain = BrainState::new(experts.clone());
        brain.show_paths(paths);
        let mut pixels = vec![slint::Rgb8Pixel::default(); width * height];
        let began = Instant::now();
        brain.toggle();
        let opened = millis(began);
        let mut now = began;
        let mut run = |brain: &mut BrainState, busy: bool| {
            let began = Instant::now();
            for frame in 0..120 {
                if busy && frame % 4 != 3 {
                    experts.report(recording.next_step());
                }
                now += Duration::from_millis(50);
                brain.update(now, Phase::Output, 0.1);
                paint::paint(brain, &mut pixels, width, height);
            }
            millis(began) / 120.0
        };
        let (idle, busy) = (run(&mut brain, false), run(&mut brain, true));
        let began = Instant::now();
        brain.toggle();
        println!(
            "{width}x{height}, paths {paths}: open {opened:.1} ms, frame {idle:.2} ms at rest, \
             {busy:.2} ms firing, close {:.2} ms",
            millis(began)
        );
    }
}

#[test]
fn a_model_without_expert_data_stays_dark() {
    let mut brain = BrainState::new(Arc::default());
    brain.toggle();
    brain.update(Instant::now(), Phase::Output, 0.0);
    assert!(!brain.is_glowing());
    assert_eq!(brain.label(), "No data");
}

#[test]
fn every_expert_has_its_own_place_inside_the_brain() {
    let (mesh, places) = mesh::load();
    assert_eq!(places.len(), LAYERS * EXPERTS);
    assert!(places[0].z < places[(LAYERS - 1) * EXPERTS].z);
    // The drawn outline must have room for a glow around every dot, from all sides. The stem
    // is left out, because it would make the outline look wider than the brain.
    for turn in 0..36 {
        let projection = Projection::new(f64::from(turn) * std::f64::consts::TAU / 36.0);
        let flat = |at: Vec3| {
            let at = projection.project(at);
            (at.x, at.y)
        };
        let mut hull = Hull::default();
        let brain = mesh.surface.iter().filter(|point| point.at.y > -13.0);
        hull.build(&mut brain.map(|point| flat(point.at)).collect());
        for &place in &places {
            assert!(hull.margin(flat(place)) > 1.5, "at {turn}");
        }
    }
}

#[test]
fn layers_without_data_leave_no_hole() {
    let (_, places) = mesh::load();
    let mut covered = [true; LAYERS];
    covered[LAYERS - 2..].fill(false);
    let shared = mesh::share_out(places.clone(), &covered);
    let front = |places: &[Vec3]| places.iter().map(|at| at.z).fold(f64::MIN, f64::max);
    let recorded = &shared[..(LAYERS - 2) * EXPERTS];
    assert!(front(&places) - front(recorded) < 0.5);
    let key = |at: &Vec3| [at.x, at.y, at.z].map(f64::to_bits);
    let mut all: Vec<_> = shared.iter().map(key).collect();
    let mut baked: Vec<_> = places.iter().map(key).collect();
    all.sort_unstable();
    baked.sort_unstable();
    assert_eq!(all, baked);
}
