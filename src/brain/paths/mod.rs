//! Threads between the neurons, and the paths that light up along them.
//!
//! The faint threads are always there and mean nothing by themselves. A lit path is real: it
//! goes from the first layer to the last through experts that one step of the model used, and
//! prefers those the model gave the most weight. A step takes about 25 ms, too fast to see, so
//! only a few steps a second get a path, and its spark takes about a second.

mod curve;
mod draw;
mod hair;
mod route;
#[cfg(test)]
mod tests;
mod threads;

use super::geometry::Vec3;
use super::Neuron;
use crate::experts::ExpertUse;
pub(super) use draw::{draw_routes, draw_threads};
use route::Finder;
use threads::Threads;

/// Seconds between two steps that are shown as paths.
const PAUSE: f32 = 0.4;
/// Paths of one step.
const PATHS: usize = 3;
/// Seconds the spark takes from the first layer to the last.
const TRAVEL: f32 = 1.05;
/// Seconds after which the whole path is dark again.
const LIFE: f32 = 1.7;

/// One path on its way through the brain.
struct Route {
    started: f32,
    curve: Vec<Vec3>,
}

pub(super) struct Paths {
    threads: Threads,
    routes: Vec<Route>,
    finder: Finder,
    next_at: f32,
    /// Places on screen, kept from frame to frame.
    placed: Vec<draw::Placed>,
}

impl Paths {
    pub(super) fn new(neurons: &[Neuron]) -> Self {
        Self {
            threads: Threads::grow(neurons),
            routes: Vec::new(),
            finder: Finder::default(),
            next_at: 0.0,
            placed: Vec::new(),
        }
    }

    /// Forget the paths that are dark, and light the next ones when it is time.
    pub(super) fn update(&mut self, time: f32, step: &[ExpertUse], neurons: &[Neuron]) {
        self.routes.retain(|route| time - route.started < LIFE);
        if step.is_empty() || time < self.next_at {
            return;
        }
        self.next_at = time + PAUSE;
        self.finder.read(step, neurons);
        for _ in 0..PATHS {
            let Some(experts) = self.finder.strongest() else { break };
            let places: Vec<Vec3> = experts.iter().map(|&id| neurons[id].at).collect();
            let mut curve = Vec::new();
            curve::through(&places, 6, &mut curve);
            self.routes.push(Route { started: time, curve });
        }
    }

    pub(super) fn is_moving(&self) -> bool {
        !self.routes.is_empty()
    }
}
