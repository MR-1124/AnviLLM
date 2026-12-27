//! Draws the threads, the lit paths and the sparks on them.

use super::hair::hair;
use super::{Paths, LIFE, TRAVEL};
use crate::brain::canvas::{Light, Surface};
use crate::brain::color::{background, Rgb, COLORS};
use crate::brain::geometry::{Projection, Vec3};
use crate::brain::view::View;

/// A thread at rest, at the front of the brain.
const THREAD: Rgb = Rgb::new(44, 84, 92);
const TWIG_PART: f32 = 0.6;
/// Threads further back than this would only blur the picture, as with the dots.
const BACK: f32 = 0.42;
/// Two lit paths that lie on top of each other must not turn white.
const PATH: f32 = 1.0;
/// How fast a path gets dark behind its spark, in lengths of the whole path.
const TAIL: f32 = 2.2;
/// One soft light for so many short lines of a path.
const HALO: usize = 2;
const SPARK: Rgb = Rgb::new(206, 224, 250);

#[derive(Clone, Copy)]
pub(super) struct Placed {
    at: (f32, f32),
    front: f32,
}

fn place(points: &[Vec3], view: &View, projection: &Projection, placed: &mut Vec<Placed>) {
    placed.clear();
    placed.extend(points.iter().map(|&point| {
        let point = projection.project(point);
        Placed { at: view.at(point.x, point.y), front: point.front as f32 }
    }));
}

pub(in crate::brain) fn draw_threads(
    surface: &mut Surface,
    paths: &mut Paths,
    view: &View,
    projection: &Projection,
) {
    let Paths { threads, placed, .. } = paths;
    place(&threads.points, view, projection, placed);
    for &(first, end, twig) in &threads.strands {
        for pair in placed[first..end].windows(2) {
            let front = pair[0].front;
            if front < BACK {
                continue;
            }
            let strength = (front - BACK * 0.6) * 1.5 * if twig { TWIG_PART } else { 1.0 };
            hair(surface, pair[0].at, pair[1].at, THREAD.scale(strength));
        }
        // Both kinds begin at a neuron, which gets a small body.
        let body = placed[first];
        if !twig && body.front > BACK {
            surface.spark(body.at, view.unit as f32 * 0.2, THREAD.scale(body.front * 1.6));
        }
    }
}

/// The lit paths on `surface`, and the light around their sparks into `light`.
pub(in crate::brain) fn draw_routes(
    surface: &mut Surface,
    light: &mut Light,
    paths: &mut Paths,
    time: f32,
    view: &View,
    projection: &Projection,
) {
    let unit = view.unit as f32;
    let Paths { routes, placed, .. } = paths;
    for route in routes.iter() {
        let age = time - route.started;
        place(&route.curve, view, projection, placed);
        let last = (placed.len() - 1) as f32;
        // Everything gets dark together at the end.
        let end = ((LIFE - age) / (LIFE - TRAVEL)).clamp(0.0, 1.0);
        let head = age / TRAVEL;
        for (index, pair) in placed.windows(2).enumerate() {
            let behind = head - index as f32 / last;
            if behind < 1.0 / last {
                break;
            }
            let depth = 0.3 + 0.7 * pair[0].front;
            let strength = end * depth * PATH * (0.25 + 0.75 * (-behind * TAIL).exp());
            if index % HALO == 0 {
                light.glow(pair[0].at, unit * 1.3, COLORS.on_gpu, 0.16 * strength);
            }
            let color = COLORS.on_gpu.mix(SPARK, 0.25 + 0.6 * (-behind * 6.0).exp());
            surface.line(
                pair[0].at,
                pair[1].at,
                (unit * 0.24).max(1.2),
                background().mix(color, strength),
            );
        }
        if head < 1.0 {
            let at = head * last;
            let (from, to) = (placed[at as usize], placed[at as usize + 1]);
            let mix = |a: f32, b: f32| a + (b - a) * at.fract();
            let center = (mix(from.at.0, to.at.0), mix(from.at.1, to.at.1));
            let depth = 0.35 + 0.65 * from.front;
            // It comes and goes softly at both ends.
            let soft = (head.min(1.0 - head) * 12.0).min(1.0);
            light.glow(center, unit * 2.2, COLORS.on_gpu, 0.5 * depth * soft);
            surface.spark(center, unit * 0.30, SPARK.scale(depth * soft));
        }
    }
}
