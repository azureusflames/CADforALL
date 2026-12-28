//! Assignment of component outer boundaries (CW cycles) as holes of the
//! smallest enclosing bounded face of another component.

use super::faces::{oriented, Cycle};
use super::graph::Graph;
use cad_core::UnionFind;

pub(crate) use cad_core::point_in_poly as point_in_polygon;

/// Returns (bounded face cycle, hole cycles) for every bounded face.
pub(crate) fn assign_holes(g: &Graph, cycles: &[Cycle], min_area: f64) -> Vec<(usize, Vec<usize>)> {
    let mut uf = UnionFind::new(g.verts.len());
    for e in &g.edges {
        uf.union(e.v0 as u32, e.v1 as u32);
    }
    let comps: Vec<u32> = cycles.iter().map(|c| uf.find(g.edges[c.hes[0].edge].v0 as u32)).collect();
    let faces: Vec<usize> = (0..cycles.len()).filter(|i| cycles[*i].area > min_area).collect();
    let mut out: Vec<(usize, Vec<usize>)> = faces.iter().map(|f| (*f, Vec::new())).collect();
    for (ci, c) in cycles.iter().enumerate() {
        if c.area >= -min_area {
            continue;
        }
        let probe = oriented(g, c.hes[0]).point_at(0.5);
        let best = faces
            .iter()
            .enumerate()
            .filter(|(_, f)| comps[**f] != comps[ci] && point_in_polygon(probe, &cycles[**f].polyline))
            .min_by(|a, b| cycles[*a.1].area.total_cmp(&cycles[*b.1].area));
        if let Some((k, _)) = best {
            out[k].1.push(ci);
        }
    }
    out
}
