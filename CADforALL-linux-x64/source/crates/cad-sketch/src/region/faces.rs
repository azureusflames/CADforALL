//! Minimal face cycles of the planar graph via a half-edge walk.

use super::graph::Graph;
use crate::geom::{curvature_at, tangent_at};
use cad_core::{cross2, DVec2};
use cad_geom::Curve2;
use std::cmp::Ordering;
use std::f64::consts::TAU;

/// A directed use of an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HalfEdge {
    pub edge: usize,
    pub forward: bool,
}

impl HalfEdge {
    fn id(self) -> usize {
        self.edge * 2 + usize::from(!self.forward)
    }
    fn twin(self) -> HalfEdge {
        HalfEdge { edge: self.edge, forward: !self.forward }
    }
}

/// A closed face boundary (face on the left); positive area = bounded face.
#[derive(Clone, Debug)]
pub(crate) struct Cycle {
    pub hes: Vec<HalfEdge>,
    pub area: f64,
    pub polyline: Vec<DVec2>,
}

/// Curve of a half-edge in its traversal direction.
pub(crate) fn oriented(g: &Graph, h: HalfEdge) -> Curve2 {
    let c = &g.edges[h.edge].curve;
    if h.forward { c.clone() } else { c.reversed() }
}

fn origin(g: &Graph, h: HalfEdge) -> usize {
    let e = &g.edges[h.edge];
    if h.forward { e.v0 } else { e.v1 }
}

fn dest(g: &Graph, h: HalfEdge) -> usize {
    origin(g, h.twin())
}

/// (angle, curvature) of the half-edge leaving its origin.
fn departure(g: &Graph, h: HalfEdge) -> (f64, f64) {
    let c = &g.edges[h.edge].curve;
    let (t, k) = if h.forward { (tangent_at(c, 0.0), curvature_at(c, 0.0)) } else { (-tangent_at(c, 1.0), -curvature_at(c, 1.0)) };
    let mut a = t.y.atan2(t.x).rem_euclid(TAU);
    if a > TAU - 1e-10 {
        a = 0.0;
    }
    (a, k)
}

fn cmp_departure(a: (f64, f64), b: (f64, f64)) -> Ordering {
    if (a.0 - b.0).abs() > 1e-8 { a.0.total_cmp(&b.0) } else { a.1.total_cmp(&b.1) }
}

/// Trace all face cycles.
pub(crate) fn find_cycles(g: &Graph, chord: f64) -> Vec<Cycle> {
    let nv = g.verts.len();
    let mut out_he: Vec<Vec<(HalfEdge, (f64, f64))>> = vec![Vec::new(); nv];
    for e in 0..g.edges.len() {
        for forward in [true, false] {
            let h = HalfEdge { edge: e, forward };
            out_he[origin(g, h)].push((h, departure(g, h)));
        }
    }
    for list in &mut out_he {
        list.sort_by(|a, b| cmp_departure(a.1, b.1));
    }
    let next = |h: HalfEdge| -> HalfEdge {
        let v = dest(g, h);
        let list = &out_he[v];
        let t = h.twin();
        let i = list.iter().position(|(x, _)| *x == t).unwrap_or(0);
        list[(i + list.len() - 1) % list.len()].0
    };
    let mut visited = vec![false; g.edges.len() * 2];
    let mut cycles = Vec::new();
    for start_id in 0..visited.len() {
        if visited[start_id] {
            continue;
        }
        let start = HalfEdge { edge: start_id / 2, forward: start_id % 2 == 0 };
        let mut hes = Vec::new();
        let mut h = start;
        while !visited[h.id()] {
            visited[h.id()] = true;
            hes.push(h);
            h = next(h);
        }
        if h != start {
            continue; // should not happen in a valid planar graph
        }
        let polyline = cycle_polyline(g, &hes, chord);
        let area = shoelace(&polyline);
        cycles.push(Cycle { hes, area, polyline });
    }
    cycles
}

fn cycle_polyline(g: &Graph, hes: &[HalfEdge], chord: f64) -> Vec<DVec2> {
    let mut pts: Vec<DVec2> = Vec::new();
    for h in hes {
        let p = oriented(g, *h).tessellate(chord);
        let skip = usize::from(!pts.is_empty());
        pts.extend(p.into_iter().skip(skip));
    }
    pts.pop();
    pts
}

pub(crate) fn shoelace(p: &[DVec2]) -> f64 {
    (0..p.len()).map(|i| cross2(p[i], p[(i + 1) % p.len()])).sum::<f64>() * 0.5
}
