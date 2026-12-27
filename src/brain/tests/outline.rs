//! The outline around a set of points, to check that every expert is drawn inside it.

pub fn hull_cross(origin: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - origin.0) * (b.1 - origin.1) - (a.1 - origin.1) * (b.0 - origin.0)
}

pub fn build_convex_hull(points: &mut Vec<(f64, f64)>, out: &mut Vec<(f64, f64)>) {
    out.clear();
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    points.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
    if points.len() <= 2 {
        out.extend_from_slice(points);
        return;
    }
    for &p in points.iter() {
        while out.len() >= 2 && hull_cross(out[out.len() - 2], out[out.len() - 1], p) <= 0.0 {
            out.pop();
        }
        out.push(p);
    }
    let length = out.len();
    if length < 2 {
        return;
    }
    let turn_at = length + 1;
    for &p in points.iter().rev().skip(1) {
        while out.len() >= turn_at
            && hull_cross(out[out.len() - 2], out[out.len() - 1], p) <= 0.0
        {
            out.pop();
        }
        out.push(p);
    }
    out.pop();
}

#[derive(Clone, Copy)]
pub struct HullEdge {
    ax: f64,
    ay: f64,
    dx: f64,
    dy: f64,
    inv_len: f64,
}

/// Convex hull with pre-normalized edge coefficients so margin checks need no sqrt.
#[derive(Default)]
pub struct Hull {
    vertices: Vec<(f64, f64)>,
    edges: Vec<HullEdge>,
}

impl Hull {
    pub fn build(&mut self, points: &mut Vec<(f64, f64)>) {
        self.edges.clear();
        build_convex_hull(points, &mut self.vertices);
        if self.vertices.len() < 3 {
            return;
        }
        self.edges.reserve(self.vertices.len());
        for index in 0..self.vertices.len() {
            let a = self.vertices[index];
            let b = self.vertices[(index + 1) % self.vertices.len()];
            let dx = b.0 - a.0;
            let dy = b.1 - a.1;
            let len = (dx * dx + dy * dy).sqrt();
            if len <= 1e-9 {
                continue;
            }
            self.edges.push(HullEdge {
                ax: a.0,
                ay: a.1,
                dx,
                dy,
                inv_len: 1.0 / len,
            });
        }
    }

    pub fn margin(&self, point: (f64, f64)) -> f64 {
        if self.vertices.len() < 3 || self.edges.is_empty() {
            return f64::NEG_INFINITY;
        }
        let mut margin = f64::INFINITY;
        for edge in &self.edges {
            let cross = edge.dx * (point.1 - edge.ay) - edge.dy * (point.0 - edge.ax);
            margin = margin.min(cross * edge.inv_len);
        }
        margin
    }
}
