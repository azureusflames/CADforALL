//! Plane sections: clip a mesh against a cutting plane and recover the cut loops.

mod hatch;

pub use hatch::hatch_lines;

use crate::geometry::FeatureEdge;
use cad_core::DVec3;
use cad_mesh::Mesh;
use std::collections::HashMap;

/// Kept half of a mesh plus the closed loops on the cutting plane.
#[derive(Clone, Debug, Default)]
pub struct CutResult {
    pub kept: Mesh,
    pub loops: Vec<Vec<DVec3>>,
}

/// Keep the part of `mesh` with `(p - origin)·normal ≤ 0`; vertices on the
/// plane count as kept. Cut vertices are shared via the mesh edge they lie on,
/// so loops chain exactly.
pub fn cut_mesh(mesh: &Mesh, origin: DVec3, normal: DVec3) -> CutResult {
    let d: Vec<f64> = mesh.positions.iter().map(|p| (*p - origin).dot(normal)).collect();
    let removed = |i: u32| d[i as usize] > 0.0;
    let mut kept = Mesh { positions: mesh.positions.clone(), ..Default::default() };
    let mut cut_vertex: HashMap<(u32, u32), u32> = HashMap::new();
    let mut segments: Vec<(u32, u32)> = Vec::new();
    for (t, tri) in mesh.triangles.iter().enumerate() {
        let fid = mesh.face_ids.get(t).copied().unwrap_or(0);
        let n_removed = tri.iter().filter(|&&v| removed(v)).count();
        if n_removed == 0 {
            kept.triangles.push(*tri);
            kept.face_ids.push(fid);
            continue;
        }
        if n_removed == 3 {
            continue;
        }
        let mut poly: Vec<u32> = Vec::with_capacity(4);
        let mut cuts: Vec<u32> = Vec::with_capacity(2);
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            if !removed(a) {
                poly.push(a);
            }
            if removed(a) != removed(b) {
                let key = (a.min(b), a.max(b));
                let v = *cut_vertex.entry(key).or_insert_with(|| {
                    let (p, q) = (key.0 as usize, key.1 as usize);
                    let s = d[p] / (d[p] - d[q]);
                    kept.positions.push(mesh.positions[p] + (mesh.positions[q] - mesh.positions[p]) * s);
                    (kept.positions.len() - 1) as u32
                });
                poly.push(v);
                cuts.push(v);
            }
        }
        for k in 1..poly.len() - 1 {
            kept.triangles.push([poly[0], poly[k], poly[k + 1]]);
            kept.face_ids.push(fid);
        }
        if cuts.len() == 2 && cuts[0] != cuts[1] {
            segments.push((cuts[0], cuts[1]));
        }
    }
    let loops = chain_loops(&segments).into_iter().map(|l| l.iter().map(|&v| kept.positions[v as usize]).collect()).collect();
    CutResult { kept, loops }
}

/// Chain undirected segments into closed (or, if broken, open) vertex loops.
fn chain_loops(segments: &[(u32, u32)]) -> Vec<Vec<u32>> {
    let mut adj: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, (a, b)) in segments.iter().enumerate() {
        adj.entry(*a).or_default().push(i);
        adj.entry(*b).or_default().push(i);
    }
    let mut used = vec![false; segments.len()];
    let mut loops = Vec::new();
    for s in 0..segments.len() {
        if used[s] {
            continue;
        }
        used[s] = true;
        let (start, mut cur) = segments[s];
        let mut lp = vec![start];
        while cur != start {
            lp.push(cur);
            let Some(&next) = adj[&cur].iter().find(|&&i| !used[i]) else { break };
            used[next] = true;
            let (a, b) = segments[next];
            cur = if a == cur { b } else { a };
        }
        if lp.len() >= 3 {
            loops.push(lp);
        }
    }
    loops
}

/// Clip feature edge polylines to the kept half-space.
pub fn clip_edges(edges: &[FeatureEdge], origin: DVec3, normal: DVec3) -> Vec<FeatureEdge> {
    let mut out = Vec::new();
    for e in edges {
        let mut cur: Vec<DVec3> = Vec::new();
        for w in e.points.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (da, db) = ((a - origin).dot(normal), (b - origin).dot(normal));
            if da > 0.0 && db > 0.0 {
                flush(&mut cur, e, &mut out);
                continue;
            }
            let pa = if da > 0.0 { a + (b - a) * (da / (da - db)) } else { a };
            let pb = if db > 0.0 { a + (b - a) * (da / (da - db)) } else { b };
            if cur.last() != Some(&pa) {
                flush(&mut cur, e, &mut out);
                cur.push(pa);
            }
            cur.push(pb);
            if db > 0.0 {
                flush(&mut cur, e, &mut out);
            }
        }
        flush(&mut cur, e, &mut out);
    }
    out
}

fn flush(cur: &mut Vec<DVec3>, e: &FeatureEdge, out: &mut Vec<FeatureEdge>) {
    if cur.len() >= 2 {
        out.push(FeatureEdge { points: std::mem::take(cur), kind: e.kind });
    }
    cur.clear();
}
