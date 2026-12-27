//! The faint threads that are always there: long ones from the back of the brain to the front,
//! and short twigs on them. They are worked out once, when the panel opens.

use super::curve::{distance, through};
use crate::brain::geometry::Vec3;
use crate::brain::Neuron;
use crate::experts::{EXPERTS, LAYERS};

const FIBRES: usize = 50;
/// Layers from one neuron on a fibre to the next. Long steps give calm lines.
const REACH: usize = 7;
/// Short lines between two neurons, for a fibre and for a twig.
const FIBRE_PARTS: usize = 5;
const TWIG_PARTS: usize = 3;
/// Twigs that are tried on each neuron of a fibre.
const TWIGS: usize = 2;
/// How far a twig may reach.
const TWIG: std::ops::Range<f64> = 2.5..6.5;
/// A thread rather goes this much further than across the gap between the halves.
const GAP: f64 = 7.0;

pub(super) struct Threads {
    pub(super) points: Vec<Vec3>,
    /// Points that belong together: first, end, and whether it is only a twig.
    pub(super) strands: Vec<(usize, usize, bool)>,
}

impl Threads {
    pub(super) fn grow(neurons: &[Neuron]) -> Self {
        let mut grown = Self { points: Vec::new(), strands: Vec::new() };
        let mut taken = vec![false; neurons.len()];
        for fibre in 0..FIBRES {
            // They start in different layers, so they don't all end at the same places.
            let first = fibre % (2 * REACH) * EXPERTS + fibre * EXPERTS / FIBRES;
            let nodes = follow(neurons, &mut taken, first);
            let places: Vec<Vec3> = nodes.iter().map(|&node| neurons[node].at).collect();
            grown.add(&places, FIBRE_PARTS, false);
            for index in 0..nodes.len() * TWIGS {
                let seed = (fibre * 7 + index) as u32;
                if let Some(twig) = twig(neurons, &mut taken, nodes[index / TWIGS], seed) {
                    grown.add(&twig, TWIG_PARTS, true);
                }
            }
        }
        grown.points.shrink_to_fit();
        grown.strands.shrink_to_fit();
        grown
    }

    fn add(&mut self, places: &[Vec3], parts: usize, twig: bool) {
        let first = self.points.len();
        through(places, parts, &mut self.points);
        self.strands.push((first, self.points.len(), twig));
    }
}

/// From neuron to neuron towards the front, going on in the same direction where it can.
fn follow(neurons: &[Neuron], taken: &mut [bool], first: usize) -> Vec<usize> {
    let mut at = neurons[first].at;
    let mut nodes = vec![first];
    let mut drift = (0.0, 0.0);
    for layer in (first / EXPERTS + REACH..LAYERS).step_by(REACH) {
        let wanted = Vec3 { x: at.x + drift.0, y: at.y + drift.1, z: at.z };
        let next = nearest(neurons, taken, layer * EXPERTS..(layer + 1) * EXPERTS, |place| {
            distance(place, wanted) + crossing(at, place)
        });
        let Some(next) = next else { break };
        taken[next] = true;
        let place = neurons[next].at;
        drift = ((place.x - at.x) * 0.6, (place.y - at.y) * 0.6);
        at = place;
        nodes.push(next);
    }
    nodes
}

/// A short side branch that bends on its way.
fn twig(neurons: &[Neuron], taken: &mut [bool], node: usize, seed: u32) -> Option<[Vec3; 3]> {
    let (from, layer) = (neurons[node].at, node / EXPERTS);
    // Any fixed direction will do, as long as neighbours don't share it.
    let turn = f64::from(seed) * 2.4;
    let wanted = Vec3 { x: from.x + 4.0 * turn.cos(), y: from.y + 4.0 * turn.sin(), z: from.z + 1.0 };
    // The layers next to it are the ones close by.
    let near = (layer.saturating_sub(3) * EXPERTS)..((layer + 5).min(LAYERS) * EXPERTS);
    let end = nearest(neurons, taken, near, |place| {
        distance(place, wanted) + crossing(from, place)
    })?;
    let to = neurons[end].at;
    if !TWIG.contains(&distance(from, to)) {
        return None;
    }
    taken[end] = true;
    let bend = 0.16;
    let middle = Vec3 {
        x: (from.x + to.x) * 0.5 - (to.y - from.y) * bend,
        y: (from.y + to.y) * 0.5 + (to.x - from.x) * bend,
        z: (from.z + to.z) * 0.5,
    };
    Some([from, middle, to])
}

/// What it costs to go to the other half.
pub(super) fn crossing(from: Vec3, to: Vec3) -> f64 {
    if from.x * to.x < 0.0 { GAP } else { 0.0 }
}

fn nearest(
    neurons: &[Neuron],
    taken: &[bool],
    among: std::ops::Range<usize>,
    cost: impl Fn(Vec3) -> f64,
) -> Option<usize> {
    among
        .filter(|&id| !taken[id])
        .map(|id| (id, cost(neurons[id].at)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}
