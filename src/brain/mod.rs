//! Live expert view, opened with Ctrl+B.
//!
//! Each dot is one expert in one layer of the model. It flashes when the model uses that
//! expert, in a colour that says where the expert was. Nothing else makes it flash: without
//! activity the brain only turns slowly. While the panel is closed nothing here runs.

use std::sync::Arc;
use std::time::Instant;

use crate::experts::{ExpertBoard, ExpertUse, Place, Source, EXPERTS, LAYERS};

mod bars;
mod canvas;
pub mod color;
mod geometry;
mod mesh;
mod paths;
pub mod paint;
mod phase;
mod stamp;
mod view;

use color::Rgb;
use geometry::Vec3;
pub use phase::Phase;

use mesh::Mesh;
use paths::Paths;

const LATITUDE_RINGS: usize = 4;
const CONTEXT_RING_BOOST: f32 = 0.35;
/// Seconds after which a used expert looks like one at rest.
const GLOW_SECONDS: f32 = 1.1;

/// One expert of one layer.
#[derive(Clone, Copy)]
struct Neuron {
    at: Vec3,
    /// Seconds on the view's clock when it was last used.
    used_at: f32,
    place: Place,
    uses: u32,
    /// The feed reports this expert's layer.
    covered: bool,
}

/// What the last step used in one layer.
#[derive(Clone, Copy, Default)]
struct LayerUse {
    total: u16,
    copied: u16,
    cpu: u16,
}

#[derive(Default)]
struct Totals {
    total: f32,
    on_gpu: f32,
}

pub struct BrainState {
    experts: Arc<ExpertBoard>,
    source: Source,
    /// Built when the panel opens and dropped when it closes.
    mesh: Option<Mesh>,
    scratch: paint::Scratch,
    /// `false`: the brain as it was before it had threads.
    with_paths: bool,
    /// Built and dropped together with the mesh.
    paths: Option<Paths>,
    neurons: Vec<Neuron>,
    layers: Vec<LayerUse>,
    last_step: Vec<ExpertUse>,
    steps: u32,
    /// Counts over roughly the last hundred steps.
    recent: Totals,
    inspected: Option<usize>,
    context: f32,
    phase_color: Rgb,
    started: Instant,
    last_tick: Option<Instant>,
    time: f32,
    angle: f64,
    spin_speed: f32,
}

impl BrainState {
    pub fn new(experts: Arc<ExpertBoard>) -> Self {
        Self {
            source: experts.source(),
            experts,
            mesh: None,
            scratch: paint::Scratch::default(),
            with_paths: true,
            paths: None,
            neurons: Vec::new(),
            layers: Vec::new(),
            last_step: Vec::new(),
            steps: 0,
            recent: Totals::default(),
            inspected: None,
            context: 0.0,
            phase_color: Rgb::new(0, 175, 148),
            started: Instant::now(),
            last_tick: None,
            time: 0.0,
            angle: 0.7,
            spin_speed: Phase::Idle.spin_speed(),
        }
    }

    /// With threads and lit paths, or as it was before.
    pub fn show_paths(&mut self, with_paths: bool) {
        self.with_paths = with_paths;
        self.paths = (with_paths && self.visible()).then(|| Paths::new(&self.neurons));
    }

    pub fn has_paths(&self) -> bool {
        self.with_paths
    }

    /// Whether it can show the experts of this model.
    pub fn fits(&self) -> bool {
        self.experts.source().fits
    }

    pub fn visible(&self) -> bool {
        self.mesh.is_some()
    }

    pub fn toggle(&mut self) {
        if self.visible() {
            self.experts.set_requested(false);
            *self = Self { angle: self.angle, with_paths: self.with_paths, ..Self::new(self.experts.clone()) };
            return;
        }
        let (mesh, places) = mesh::load();
        self.mesh = Some(mesh);
        self.layers = vec![LayerUse::default(); LAYERS];
        let covered: Vec<bool> = (0..LAYERS).map(|layer| self.covers(layer)).collect();
        self.neurons = mesh::share_out(places, &covered)
            .into_iter()
            .enumerate()
            .map(|(id, at)| Neuron {
                at,
                used_at: -1e3,
                place: Place::Gpu,
                uses: 0,
                covered: self.covers(id / EXPERTS),
            })
            .collect();
        self.paths = self.with_paths.then(|| Paths::new(&self.neurons));
        self.experts.set_requested(true);
    }

    /// Take in the steps finished since the last frame and turn the camera.
    pub fn update(&mut self, now: Instant, phase: Phase, context: f32) {
        let step = self.last_tick.replace(now).map_or(0.0, |last| (now - last).as_secs_f32());
        self.time = (now - self.started).as_secs_f32();
        self.context = context.clamp(0.0, 1.0);
        let ease = 1.0 - (-step * 4.0).exp();
        let target = if phase == Phase::Idle { Rgb::new(0, 175, 148) } else { phase.color() };
        self.phase_color = self.phase_color.mix(target, ease);
        self.spin_speed += (phase.spin_speed() - self.spin_speed) * ease;

        // The model has been loaded while the panel was open.
        if self.experts.source() != self.source {
            self.toggle();
            self.toggle();
        }
        let steps = self.experts.take();
        let fresh = !steps.is_empty();
        for uses in steps {
            self.step(&uses);
            self.last_step = uses;
        }
        if let Some(paths) = &mut self.paths {
            let step = if fresh { self.last_step.as_slice() } else { &[] };
            paths.update(self.time, step, &self.neurons);
        }
        // Hold still while an expert is being inspected, so it stays easy to follow.
        if self.inspected.is_none() {
            self.angle += f64::from(step.min(0.5) * self.spin_speed);
        }
    }

    fn step(&mut self, uses: &[ExpertUse]) {
        self.steps += 1;
        self.layers.fill(LayerUse::default());
        let fade = 0.99;
        self.recent.total *= fade;
        self.recent.on_gpu *= fade;
        for &ExpertUse { layer, expert, place, .. } in uses {
            let index = usize::from(layer) * EXPERTS + usize::from(expert);
            let (Some(neuron), Some(layer)) =
                (self.neurons.get_mut(index), self.layers.get_mut(usize::from(layer)))
            else {
                continue;
            };
            neuron.used_at = self.time;
            neuron.place = place;
            neuron.uses += 1;
            layer.total += 1;
            layer.copied += u16::from(place == Place::Copied);
            layer.cpu += u16::from(place == Place::Cpu);
            self.recent.total += 1.0;
            self.recent.on_gpu += f32::from(u8::from(place == Place::Gpu));
        }
    }

    fn covers(&self, layer: usize) -> bool {
        self.source.covered[layer]
    }

    pub fn label(&self) -> &'static str {
        self.source.label
    }

    pub fn details(&self) -> &'static str {
        self.source.details
    }

    /// Whether the legend needs the colour for copied experts.
    pub fn copies(&self) -> bool {
        self.source.copies
    }

    /// Whether any flash or path is still fading.
    pub fn is_glowing(&self) -> bool {
        self.paths.as_ref().is_some_and(Paths::is_moving)
            || self.neurons.iter().any(|neuron| self.time - neuron.used_at < GLOW_SECONDS)
    }

    pub fn inspect(&mut self, neuron: Option<usize>) {
        self.inspected = neuron;
    }

    /// Step through the experts of the last step, layer by layer.
    pub fn inspect_step(&mut self, direction: isize) {
        let count = self.last_step.len() as isize;
        if count == 0 {
            return;
        }
        let index = |used: &ExpertUse| {
            usize::from(used.layer) * EXPERTS + usize::from(used.expert)
        };
        let current = self
            .inspected
            .and_then(|id| self.last_step.iter().position(|used| index(used) == id));
        let next = match current {
            Some(at) => (at as isize + direction).rem_euclid(count),
            None if direction > 0 => 0,
            None => count - 1,
        };
        self.inspected = Some(index(&self.last_step[next as usize]));
    }

    pub fn steps(&self) -> u32 {
        self.steps
    }

    /// Experts used by the last step.
    pub fn last_count(&self) -> usize {
        self.last_step.len()
    }

    /// Share of recent uses that found their expert on the GPU.
    pub fn gpu_share(&self) -> Option<f32> {
        (self.recent.total > 0.0).then(|| self.recent.on_gpu / self.recent.total * 100.0)
    }

    pub fn inspect_summary(&self) -> Option<String> {
        let id = self.inspected?;
        let neuron = self.neurons.get(id)?;
        let share = neuron.uses as f32 / self.steps.max(1) as f32 * 100.0;
        let place = match (neuron.uses, neuron.place) {
            (0, _) => "",
            (_, Place::Gpu) => " · last on the GPU",
            (_, Place::Copied) => " · last copied in",
            (_, Place::Cpu) => " · last on the CPU",
        };
        let name = format!("Layer {} · expert {}", id / EXPERTS + 1, id % EXPERTS);
        Some(if neuron.covered {
            format!("{name} · {share:.0}% of steps{place}")
        } else {
            format!("{name} · not recorded, because this layer is always on the GPU")
        })
    }
}

#[cfg(test)]
mod tests;
