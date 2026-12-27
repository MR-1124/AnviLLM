//! Draws the brain and its experts.

use slint::Rgb8Pixel;

use super::bars::draw_layers;
use super::canvas::{Light, Surface};
use super::color::{background, place_color, Rgb, NOT_RECORDED, RESTING};
use super::geometry::{Projected, Projection};
use super::mesh::Mesh;
use super::paths::{self, Paths};
use super::stamp::Stamp;
use super::view::View;
use super::{BrainState, Neuron, Place, CONTEXT_RING_BOOST, GLOW_SECONDS, LATITUDE_RINGS};

/// Extra light along the folds, which the dots follow.
const FOLD_LIGHT: f32 = 0.34;
/// How much of a flash is left beside lit paths.
const CALM: f32 = 0.7;
/// How much of the outline's lines is left in front of the threads.
const THREADED: f32 = 0.6;
const WHITE_HOT: Rgb = Rgb::new(255, 255, 240);

/// Buffers reused from frame to frame.
#[derive(Default)]
pub struct Scratch {
    /// Every neuron on screen, far to near.
    neurons: Vec<Placed>,
    /// The same, in the order of their numbers.
    unsorted: Vec<Placed>,
    light: Light,
}

impl Scratch {
    /// Sort into steps of depth, which is much cheaper than an exact order of 10,240 dots.
    fn place(&mut self, places: impl Iterator<Item = ((f32, f32), f32)>) {
        const STEPS: usize = 256;
        let step = |front: f32| ((front * STEPS as f32) as usize).min(STEPS - 1);
        self.unsorted.clear();
        self.unsorted
            .extend(places.enumerate().map(|(id, (center, front))| Placed { id, center, front }));
        let mut next = [0; STEPS];
        for placed in &self.unsorted {
            next[step(placed.front)] += 1;
        }
        let mut start = 0;
        for next in &mut next {
            start += std::mem::replace(next, start);
        }
        self.neurons.resize(self.unsorted.len(), Placed::default());
        for &placed in &self.unsorted {
            let next = &mut next[step(placed.front)];
            self.neurons[*next] = placed;
            *next += 1;
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Placed {
    id: usize,
    center: (f32, f32),
    front: f32,
}

/// The expert closest to a click that was used recently, or else any expert under it.
pub fn neuron_at(state: &BrainState, width: usize, height: usize, x: f32, y: f32) -> Option<usize> {
    let view = View::new(width, height);
    let projection = Projection::new(state.angle);
    let nearest = |reach: f64, wanted: &dyn Fn(&Neuron) -> bool| {
        let reach = (view.unit * reach) as f32;
        state
            .neurons
            .iter()
            .enumerate()
            .filter(|(_, neuron)| wanted(neuron))
            .map(|(id, neuron)| {
                let projected = projection.project(neuron.at);
                let at = view.at(projected.x, projected.y);
                (id, (at.0 - x).hypot(at.1 - y))
            })
            .filter(|&(_, distance)| distance < reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    };
    nearest(1.6, &|neuron| state.time - neuron.used_at < GLOW_SECONDS)
        .or_else(|| nearest(0.9, &|_| true))
}

pub fn paint(state: &mut BrainState, pixels: &mut [Rgb8Pixel], width: usize, height: usize) {
    if state.mesh.is_none() {
        pixels.fill(background().into());
        return;
    }
    let mut scratch = std::mem::take(&mut state.scratch);
    pixels.fill(background().into());
    let mut surface = Surface { pixels, width, height };
    let unit = View::new(width, height).unit as f32;
    let mut paths = state.paths.take();
    draw_resting(&mut surface, state, &mut scratch, paths.as_mut());
    draw_flashes(&mut surface, state, &mut scratch, unit, paths.as_mut());
    state.paths = paths;
    draw_layers(&mut surface, state);
    if let Some(found) =
        state.inspected.and_then(|id| scratch.neurons.iter().find(|placed| placed.id == id))
    {
        let width = (unit * 0.26).max(1.2);
        surface.ring(found.center, unit * 1.7, width, Rgb::new(255, 238, 120));
    }
    state.scratch = scratch;
}

/// The brain itself and every expert at rest.
fn draw_resting(
    surface: &mut Surface,
    state: &BrainState,
    scratch: &mut Scratch,
    paths: Option<&mut Paths>,
) {
    let Some(mesh) = &state.mesh else {
        return;
    };
    let view = View::new(surface.width, surface.height);
    let projection = Projection::new(state.angle);
    draw_cortex(surface, mesh, state, &view, &projection);
    draw_wires(surface, mesh, state, &view, &projection, state.is_glowing());
    if let Some(paths) = paths {
        paths::draw_threads(surface, paths, &view, &projection);
    }

    scratch.place(state.neurons.iter().map(|neuron| {
        let at = projection.project(neuron.at);
        (view.at(at.x, at.y), at.front as f32)
    }));
    let dot = Stamp::new((view.unit as f32 * 0.10).max(0.35));
    // The far half would only blur the picture.
    for placed in scratch.neurons.iter().filter(|placed| placed.front > 0.45) {
        let covered = state.neurons[placed.id].covered;
        let rest = if covered { RESTING } else { NOT_RECORDED };
        dot.draw(surface, placed.center, background().mix(rest, 0.75 * placed.front));
    }
}

/// The scanned cortex as fine dots: bright along the outline and on the ridges of the folds.
fn draw_cortex(
    surface: &mut Surface,
    mesh: &Mesh,
    state: &BrainState,
    view: &View,
    projection: &Projection,
) {
    let dot = Stamp::new((view.unit as f32 * 0.12).max(0.5));
    for point in &mesh.surface {
        let facing = projection.facing(point.normal) as f32;
        if facing < -0.12 {
            continue;
        }
        let rim = (1.0 - facing.max(0.0)).powi(3);
        let ridge = 0.5 + 0.5 * point.ridge;
        let fold = FOLD_LIGHT * point.ridge.max(0.0);
        let color = wire_color(0.08 + fold + 0.24 * ridge * ridge + 0.36 * rim, state.phase_color);
        let strength = (0.25 + fold + ridge * 0.35 + rim * 0.45).min(0.9);
        let projected = projection.project(point.at);
        dot.draw(surface, view.at(projected.x, projected.y), background().mix(color, strength));
    }
}

fn draw_wires(
    surface: &mut Surface,
    mesh: &Mesh,
    state: &BrainState,
    view: &View,
    projection: &Projection,
    glowing: bool,
) {
    let points: Vec<Projected> = mesh.points.iter().map(|&at| projection.project(at)).collect();
    for edge in &mesh.edges {
        let (from, to) = (points[edge.from], points[edge.to]);
        let front = (from.front + to.front) * 0.5;
        let mut level = 0.06 + 0.62 * (front as f32).powf(1.6);
        if let Some(ring) = edge.latitude_ring {
            // Rings light up from the bottom as the context fills.
            let lit = (state.context * LATITUDE_RINGS as f32 - ring as f32).clamp(0.0, 1.0);
            level += lit * CONTEXT_RING_BOOST;
        }
        // Step back when there is activity to look at.
        level *= if state.with_paths { THREADED } else { 1.0 } * if glowing { 0.62 } else { 0.9 };
        surface.line(
            view.at(from.x, from.y),
            view.at(to.x, to.y),
            (view.unit as f32 * (0.10 + 0.14 * front as f32)).max(0.7),
            wire_color(level.min(1.0), state.phase_color),
        );
    }
}

/// The experts used in the last second.
fn draw_flashes(
    surface: &mut Surface,
    state: &BrainState,
    scratch: &mut Scratch,
    unit: f32,
    paths: Option<&mut Paths>,
) {
    // The paths tell the story when they are there, so the single experts step back.
    let calm = if paths.is_some() { CALM } else { 1.0 };
    // A sharp flash, then a slower fade in the colour of the place.
    let shine = |placed: &Placed| {
        let neuron = &state.neurons[placed.id];
        let age = state.time - neuron.used_at;
        (age < GLOW_SECONDS).then(|| {
            let flash = (-age * 14.0).exp() * calm;
            let fade = (-age * 4.0).exp() * calm * (1.0 - age / GLOW_SECONDS);
            // A copy costs time, so it is allowed to stand out.
            let weight = if neuron.place == Place::Copied { 1.3 } else { 1.0 };
            (flash, fade, 0.35 + 0.65 * placed.front, weight, place_color(neuron.place))
        })
    };
    let Scratch { neurons, light, .. } = scratch;
    // Light first, so no glow covers a dot in front of it.
    light.clear(surface.width, surface.height);
    for placed in neurons.iter() {
        let Some((flash, fade, depth, weight, color)) = shine(placed) else {
            continue;
        };
        let strength = weight * depth * (0.27 * flash + 0.07 * fade);
        if strength > 0.01 {
            light.glow(placed.center, unit * (0.9 + 1.5 * flash) * weight, color, strength);
        }
    }
    if let Some(paths) = paths {
        let view = View::new(surface.width, surface.height);
        let projection = Projection::new(state.angle);
        paths::draw_routes(surface, light, paths, state.time, &view, &projection);
    }
    light.add_to(surface);
    for placed in neurons.iter() {
        let Some((flash, fade, depth, weight, color)) = shine(placed) else {
            continue;
        };
        let color = color.mix(WHITE_HOT, 0.75 * flash).scale(depth * (0.30 + 0.70 * fade.max(flash)));
        let radius = unit * (0.11 + 0.15 * fade + 0.16 * flash) * weight;
        surface.spark(placed.center, radius, color);
    }
}

/// Dark teal to teal to a hint of the current phase's colour.
fn wire_color(level: f32, phase: Rgb) -> Rgb {
    const DARK: Rgb = Rgb::new(12, 44, 41);
    const TEAL: Rgb = Rgb::new(0, 155, 128);
    if level < 0.4 {
        DARK.mix(TEAL, level / 0.4)
    } else {
        TEAL.mix(phase, (level - 0.4) / 0.6)
    }
}
