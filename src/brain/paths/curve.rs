//! Soft curves through places in the brain.

use crate::brain::geometry::Vec3;

/// A smooth curve that passes through every place, `parts` short lines from one to the next.
pub(super) fn through(places: &[Vec3], parts: usize, curve: &mut Vec<Vec3>) {
    let Some(&last) = places.last() else { return };
    for index in 0..places.len() - 1 {
        let near = |offset: isize| {
            places[(index as isize + offset).clamp(0, places.len() as isize - 1) as usize]
        };
        let (a, b, c, d) = (near(-1), near(0), near(1), near(2));
        for part in 0..parts {
            let t = part as f64 / parts as f64;
            // Catmull-Rom.
            let on = |a: f64, b: f64, c: f64, d: f64| {
                b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
            };
            curve.push(Vec3 {
                x: on(a.x, b.x, c.x, d.x),
                y: on(a.y, b.y, c.y, d.y),
                z: on(a.z, b.z, c.z, d.z),
            });
        }
    }
    curve.push(last);
}

pub(super) fn distance(a: Vec3, b: Vec3) -> f64 {
    let (x, y, z) = (a.x - b.x, a.y - b.y, a.z - b.z);
    (x * x + y * y + z * z).sqrt()
}
