//! What a brain is made of, and the shapes worked out ahead of time.

use super::geometry::Vec3;
use crate::experts::EXPERTS;

/// Point on the scanned cortex surface with its outward direction.
pub(super) struct SurfacePoint {
    pub(super) at: Vec3,
    pub(super) normal: Vec3,
    /// Positive on a fold's ridge, negative in the groove beside it.
    pub(super) ridge: f32,
}

pub(super) struct Edge {
    pub(super) from: usize,
    pub(super) to: usize,
    /// Rings that light up from the bottom as the context fills.
    pub(super) latitude_ring: Option<usize>,
}

pub(super) struct Mesh {
    pub(super) surface: Vec<SurfacePoint>,
    pub(super) points: Vec<Vec3>,
    pub(super) edges: Vec<Edge>,
}

/// The shape and every expert's place, worked out ahead of time by tools/bake_brain.py.
const SCAN: &[u8] = include_bytes!("../../data/brain-scan.bin");

/// The shape, and one fixed place for every expert of every layer.
///
/// Layers run from the back of the brain (first) to the front (last), so one token travels
/// forward. Every place keeps its distance to the surface, so the glow stays inside too.
pub(super) fn load() -> (Mesh, Vec<Vec3>) {
    let mut rest = SCAN.strip_prefix(b"AXB1").expect("a baked brain");
    let mut take = |length: usize| {
        let (head, tail) = rest.split_at(length);
        rest = tail;
        head
    };
    let mut counts = [0; 4];
    for count in &mut counts {
        *count = take(4).iter().rev().fold(0, |sum, &byte| sum << 8 | usize::from(byte));
    }
    let [neurons, surface, points, edges] = counts;
    let small = |bytes: &[u8]| usize::from(u16::from_le_bytes([bytes[0], bytes[1]]));
    let places = |bytes: &[u8]| -> Vec<Vec3> {
        let at = |bytes: &[u8]| f64::from(small(bytes) as u16 as i16) / 1000.0;
        bytes
            .chunks_exact(6)
            .map(|p| Vec3 { x: at(p), y: at(&p[2..]), z: at(&p[4..]) })
            .collect()
    };
    let neurons = places(take(neurons * 6));
    let surface_places = places(take(surface * 6));
    let unit = |byte: u8| f64::from(byte as i8) / 127.0;
    let surface = surface_places
        .into_iter()
        .zip(take(surface * 4).chunks_exact(4))
        .map(|(at, n)| SurfacePoint {
            at,
            normal: Vec3 { x: unit(n[0]), y: unit(n[1]), z: unit(n[2]) },
            ridge: unit(n[3]) as f32,
        })
        .collect();
    let points = places(take(points * 6));
    let edges = take(edges * 5)
        .chunks_exact(5)
        .map(|edge| Edge {
            from: small(edge),
            to: small(&edge[2..]),
            latitude_ring: (edge[4] < 255).then_some(usize::from(edge[4])),
        })
        .collect();
    (Mesh { surface, points, edges }, neurons)
}

/// Give every expert a place: layers with data from back to front, and experts of layers
/// without data evenly in between. Those never flash, so together they would leave a dark hole.
pub(super) fn share_out(places: Vec<Vec3>, covered: &[bool]) -> Vec<Vec3> {
    let silent = covered.iter().filter(|&&covered| !covered).count() * EXPERTS;
    let mut lit = Vec::with_capacity(places.len() - silent);
    let mut dark = Vec::with_capacity(silent);
    for (index, &at) in places.iter().enumerate() {
        // Goes up by one `silent` times over the whole list, at even distances.
        let count = |index: usize| index * silent / places.len();
        if count(index + 1) > count(index) { dark.push(at) } else { lit.push(at) }
    }
    let (mut lit, mut dark) = (lit.into_iter(), dark.into_iter());
    covered
        .iter()
        .flat_map(|&covered| std::iter::repeat_n(covered, EXPERTS))
        .filter_map(|covered| if covered { lit.next() } else { dark.next() })
        .collect()
}
