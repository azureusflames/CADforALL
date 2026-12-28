//! Planar graph of curve pieces: merged vertices, de-duplicated edges, pruning.

use super::arrangement::Piece;
use cad_core::DVec2;
use cad_geom::Curve2;
use std::collections::HashMap;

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

/// 2D cell-hashed vertex welder with lowest-index tie-breaking within `tol`.
pub(crate) struct VertexWelder {
    inv: f64,
    tol2: f64,
    cells: HashMap<(i64, i64), Vec<usize>>,
    overflow: Vec<usize>,
}

impl VertexWelder {
    pub fn new(tol: f64) -> Self {
        let eff_tol = if tol.is_finite() { tol.max(0.0) } else { 0.0 };
        let cell = (eff_tol * 2.0).max(1e-12);
        Self { inv: 1.0 / cell, tol2: eff_tol * eff_tol, cells: HashMap::new(), overflow: Vec::new() }
    }

    fn checked_cell(&self, p: DVec2) -> Option<(i64, i64)> {
        if !(p.x.is_finite() && p.y.is_finite()) {
            return None;
        }
        let lim = (i64::MAX - 2) as f64;
        let (sx, sy) = ((p.x * self.inv).floor(), (p.y * self.inv).floor());
        if !(sx.is_finite() && sy.is_finite()) || sx.abs() >= lim || sy.abs() >= lim {
            return None;
        }
        Some((sx as i64, sy as i64))
    }

    pub fn insert(&mut self, verts: &mut Vec<DVec2>, p: DVec2) -> usize {
        if !(p.x.is_finite() && p.y.is_finite()) {
            verts.push(p);
            return verts.len() - 1;
        }
        let cell = self.checked_cell(p);
        let mut best: Option<usize> = None;
        if let Some((cx, cy)) = cell {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let (Some(nx), Some(ny)) = (cx.checked_add(dx), cy.checked_add(dy)) else { continue };
                    if let Some(bucket) = self.cells.get(&(nx, ny)) {
                        for &idx in bucket {
                            if (verts[idx] - p).length_squared() <= self.tol2 {
                                best = Some(best.map_or(idx, |b| b.min(idx)));
                            }
                        }
                    }
                }
            }
        }
        for &idx in &self.overflow {
            if (verts[idx] - p).length_squared() <= self.tol2 {
                best = Some(best.map_or(idx, |b| b.min(idx)));
            }
        }
        if let Some(idx) = best {
            return idx;
        }
        let idx = verts.len();
        verts.push(p);
        if let Some(c) = cell {
            self.cells.entry(c).or_default().push(idx);
        } else {
            self.overflow.push(idx);
        }
        idx
    }
}

impl Graph {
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
    let mut welder = VertexWelder::new(tol);
    let mut edges: Vec<Edge> = Vec::new();
    let mut sorted = pieces;
    sorted.sort_by_key(|p| p.source);
    for p in sorted {
        let v0 = welder.insert(&mut g.verts, p.curve.start());
        let v1 = welder.insert(&mut g.verts, p.curve.end());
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
