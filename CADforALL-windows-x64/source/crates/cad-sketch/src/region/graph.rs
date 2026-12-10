//! Planar graph of curve pieces: merged vertices, de-duplicated edges, pruning.

use super::arrangement::Piece;
use cad_core::DVec2;
use cad_geom::Curve2;

#[derive(Clone, Debug)]
pub(crate) struct Edge {
    pub curve: Curve2,
    pub source: u64,
    pub v0: usize,
    pub v1: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Graph {
    pub verts: Vec<DVec2>,
    pub edges: Vec<Edge>,
    pub dangling: Vec<u64>,
}

impl Graph {
    fn vertex(&mut self, p: DVec2, tol: f64) -> usize {
        if let Some(i) = self.verts.iter().position(|v| (*v - p).length() <= tol) {
            return i;
        }
        self.verts.push(p);
        self.verts.len() - 1
    }

    /// Bounding-box diagonal of the vertices.
    pub fn size(&self) -> f64 {
        let mut lo = DVec2::splat(f64::INFINITY);
        let mut hi = DVec2::splat(f64::NEG_INFINITY);
        for e in &self.edges {
            for p in e.curve.tessellate(f64::MAX) {
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
        if lo.x <= hi.x { (hi - lo).length() } else { 0.0 }
    }
}

/// Build the graph, removing duplicate (overlapping) edges and dangling edges.
pub(crate) fn build(pieces: Vec<Piece>, tol: f64) -> Graph {
    let mut g = Graph::default();
    let mut edges: Vec<Edge> = Vec::new();
    let mut sorted = pieces;
    sorted.sort_by_key(|p| p.source);
    for p in sorted {
        let v0 = g.vertex(p.curve.start(), tol);
        let v1 = g.vertex(p.curve.end(), tol);
        if v0 == v1 {
            continue;
        }
        let mid = p.curve.point_at(0.5);
        let dup = edges.iter().any(|e| {
            ((e.v0 == v0 && e.v1 == v1) || (e.v0 == v1 && e.v1 == v0)) && (e.curve.point_at(0.5) - mid).length() <= tol * 10.0
        });
        if !dup {
            edges.push(Edge { curve: p.curve, source: p.source, v0, v1 });
        }
    }
    prune(&mut g, &mut edges);
    g.edges = edges;
    g
}

/// Iteratively drop edges with a free end (they cannot bound a face).
fn prune(g: &mut Graph, edges: &mut Vec<Edge>) {
    loop {
        let mut deg = vec![0usize; g.verts.len()];
        for e in edges.iter() {
            deg[e.v0] += 1;
            deg[e.v1] += 1;
        }
        let before = edges.len();
        let mut removed = Vec::new();
        edges.retain(|e| {
            let keep = deg[e.v0] > 1 && deg[e.v1] > 1;
            if !keep {
                removed.push(e.source);
            }
            keep
        });
        for s in removed {
            if !g.dangling.contains(&s) {
                g.dangling.push(s);
            }
        }
        if edges.len() == before {
            break;
        }
    }
    g.dangling.sort_unstable();
}
