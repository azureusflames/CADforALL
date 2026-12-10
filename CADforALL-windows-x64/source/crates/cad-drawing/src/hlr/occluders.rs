//! Projected occluders: front-facing triangles and planar section caps.

use crate::geometry::point_in_loops;
use cad_core::DVec2;

/// A front-facing triangle in view space with a linear depth function.
pub struct Tri2 {
    pub p: [DVec2; 3],
    /// Inward unit edge normals and offsets: inside ⇔ n·x - c ≥ -eps.
    pub edges: [(DVec2, f64); 3],
    pub depth0: f64,
    pub grad: DVec2,
    pub max_depth: f64,
    pub lo: DVec2,
    pub hi: DVec2,
}

impl Tri2 {
    /// Build from CCW projected points and depths; `None` if degenerate.
    pub fn new(p: [DVec2; 3], d: [f64; 3], min_area2: f64) -> Option<Tri2> {
        let e1 = p[1] - p[0];
        let e2 = p[2] - p[0];
        let det = e1.perp_dot(e2);
        if det <= min_area2 {
            return None;
        }
        let (dd1, dd2) = (d[1] - d[0], d[2] - d[0]);
        let grad = DVec2::new((dd1 * e2.y - dd2 * e1.y) / det, (e1.x * dd2 - e2.x * dd1) / det);
        let edges = [0, 1, 2].map(|i| {
            let e = p[(i + 1) % 3] - p[i];
            let n = DVec2::new(-e.y, e.x) / e.length();
            (n, n.dot(p[i]))
        });
        Some(Tri2 {
            p,
            edges,
            depth0: d[0] - grad.dot(p[0]),
            grad,
            max_depth: d[0].max(d[1]).max(d[2]),
            lo: p[0].min(p[1]).min(p[2]),
            hi: p[0].max(p[1]).max(p[2]),
        })
    }
    pub fn depth_at(&self, x: DVec2) -> f64 {
        self.depth0 + self.grad.dot(x)
    }
    /// Inclusive point-in-triangle test with tolerance.
    pub fn contains(&self, x: DVec2, eps: f64) -> bool {
        self.edges.iter().all(|(n, c)| n.dot(x) - c >= -eps)
    }
}

/// A planar region (section cap) at constant depth, even-odd over loops.
pub struct Cap {
    pub loops: Vec<Vec<DVec2>>,
    pub depth: f64,
    pub lo: DVec2,
    pub hi: DVec2,
}

impl Cap {
    pub fn new(loops: Vec<Vec<DVec2>>, depth: f64) -> Cap {
        let mut lo = DVec2::splat(f64::INFINITY);
        let mut hi = DVec2::splat(f64::NEG_INFINITY);
        for p in loops.iter().flatten() {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
        Cap { loops, depth, lo, hi }
    }
    /// Strict interior test (points on the cap outline are not covered).
    pub fn covers(&self, x: DVec2, eps: f64) -> bool {
        if x.cmplt(self.lo).any() || x.cmpgt(self.hi).any() || !point_in_loops(x, &self.loops) {
            return false;
        }
        let near_edge = self.loops.iter().any(|l| {
            (0..l.len()).any(|i| super::segment_distance(x, l[i], l[(i + 1) % l.len()]) <= eps)
        });
        !near_edge
    }
}
