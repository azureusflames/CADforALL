//! Assignment of component outer boundaries (CW cycles) as holes of the
//! smallest enclosing bounded face of another component.

use super::faces::{oriented, Cycle};
use super::graph::Graph;
use cad_core::DVec2;

fn find(p: &mut [usize], mut i: usize) -> usize {
    while p[i] != i {
        p[i] = p[p[i]];
        i = p[i];
    }
    i
}

/// Even-odd point-in-polygon test.
pub(crate) fn point_in_polygon(p: DVec2, poly: &[DVec2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if p.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Returns (bounded face cycle, hole cycles) for every bounded face.
pub(crate) fn assign_holes(g: &Graph, cycles: &[Cycle], min_area: f64) -> Vec<(usize, Vec<usize>)> {
    let mut parent: Vec<usize> = (0..g.verts.len()).collect();
    for e in &g.edges {
        let (a, b) = (find(&mut parent, e.v0), find(&mut parent, e.v1));
        parent[a] = b;
    }
    let comp = |c: &Cycle, parent: &mut Vec<usize>| find(parent, g.edges[c.hes[0].edge].v0);
    let comps: Vec<usize> = cycles.iter().map(|c| comp(c, &mut parent)).collect();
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
