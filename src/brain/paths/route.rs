//! Finds the strongest path through the experts of one step.

use super::curve::distance;
use super::threads::crossing;
use crate::brain::geometry::Vec3;
use crate::brain::Neuron;
use crate::experts::{ExpertUse, EXPERTS, LAYERS};

/// A path passes one expert in every group of so many layers. One in each layer would only zigzag.
pub(super) const HOP: usize = 4;
const GROUPS: usize = LAYERS / HOP;
/// How much further a path goes for the expert with the most weight in its layer, compared with
/// one that has none.
const WEIGHT: f64 = 9.0;
/// The next path of the same step keeps this far away from the one before.
const APART: f64 = 7.0;

struct Candidate {
    id: usize,
    at: Vec3,
    /// 0 to 1, compared with the strongest of its layer.
    strength: f64,
    /// Too close to a path that is already there.
    crowded: bool,
    /// Cost of the best way here, and where it came from in the group before.
    cost: f64,
    from: usize,
}

/// Keeps its lists from one step to the next.
#[derive(Default)]
pub(super) struct Finder {
    groups: [Vec<Candidate>; GROUPS],
}

impl Finder {
    pub(super) fn read(&mut self, step: &[ExpertUse], neurons: &[Neuron]) {
        self.groups.iter_mut().for_each(Vec::clear);
        let id = |used: &ExpertUse| usize::from(used.layer) * EXPERTS + usize::from(used.expert);
        // The recording and the older engine don't say the weight. There, the experts used most
        // often so far count as the strongest.
        let weighted = step.iter().any(|used| used.weight > 0);
        let strength = |used: &ExpertUse| {
            if weighted { f64::from(used.weight) } else { f64::from(neurons[id(used)].uses) }
        };
        let mut most = [0.0_f64; LAYERS];
        let known = |used: &&ExpertUse| usize::from(used.layer) < LAYERS && id(used) < neurons.len();
        for used in step.iter().filter(known) {
            let most = &mut most[usize::from(used.layer)];
            *most = most.max(strength(used));
        }
        for used in step.iter().filter(known) {
            let layer = usize::from(used.layer);
            self.groups[layer / HOP].push(Candidate {
                id: id(used),
                at: neurons[id(used)].at,
                strength: strength(used) / most[layer].max(1e-9),
                crowded: false,
                cost: 0.0,
                from: 0,
            });
        }
    }

    /// The best way from the first layers to the last: experts with much weight, close together.
    /// Asked again, it finds the next best one somewhere else.
    pub(super) fn strongest(&mut self) -> Option<Vec<usize>> {
        for group in 0..GROUPS {
            let (before, rest) = self.groups.split_at_mut(group);
            for candidate in &mut rest[0] {
                let own = WEIGHT * (1.0 - candidate.strength) + if candidate.crowded { 40.0 } else { 0.0 };
                let (from, way) = match before.last() {
                    None => (0, 0.0),
                    Some(before) => before
                        .iter()
                        .enumerate()
                        .map(|(index, from)| {
                            // Squared, so that several short ways win over one long one.
                            let long = distance(from.at, candidate.at) + crossing(from.at, candidate.at);
                            (index, from.cost + long * long * 0.14)
                        })
                        .min_by(|a, b| a.1.total_cmp(&b.1))?,
                };
                candidate.from = from;
                candidate.cost = way + own;
            }
        }
        let mut found = Vec::with_capacity(GROUPS);
        let ends = self.groups[GROUPS - 1].iter().enumerate();
        let mut index = ends.min_by(|a, b| a.1.cost.total_cmp(&b.1.cost))?.0;
        for group in self.groups.iter_mut().rev() {
            let (id, at, from) = (group[index].id, group[index].at, group[index].from);
            for other in group {
                other.crowded |= distance(other.at, at) < APART;
            }
            found.push(id);
            index = from;
        }
        found.reverse();
        Some(found)
    }
}
