//! Group mesh triangles into planar patches and extract boundary loops.

use cad_core::{DVec2, DVec3, Plane};
use cad_mesh::Mesh;
use std::collections::HashMap;

/// A planar polygon face: outer loop first, then holes (vertex indices,
/// counter-clockwise around `normal` for the outer loop).
#[derive(Clone, Debug)]
pub struct PolyFace {
    pub normal: DVec3,
    pub origin: DVec3,
    pub loops: Vec<Vec<u32>>,
}

fn tri_normal(m: &Mesh, t: &[u32; 3]) -> DVec3 {
    let [a, b, c] = t.map(|i| m.positions[i as usize]);
    let n = (b - a).cross(c - a);
    let l = n.length();
    if l > 1e-300 { n / l } else { DVec3::ZERO }
}

/// Flood-fill coplanar, edge-connected triangles with equal face id.
pub fn group_patches(m: &Mesh, dist_tol: f64) -> Vec<Vec<usize>> {
    let nt = m.triangles.len();
    let mut edge_tris: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (i, t) in m.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edge_tris.entry((a.min(b), a.max(b))).or_default().push(i);
        }
    }
    let normals: Vec<DVec3> = m.triangles.iter().map(|t| tri_normal(m, t)).collect();
    let fid = |i: usize| m.face_ids.get(i).copied().unwrap_or(0);
    let mut patch_of = vec![usize::MAX; nt];
    let mut patches = Vec::new();
    // Seed with non-degenerate triangles first so that slivers join a real plane.
    let mut order: Vec<usize> = (0..nt).collect();
    order.sort_by_key(|&i| normals[i] == DVec3::ZERO);
    for &seed in &order {
        if patch_of[seed] != usize::MAX {
            continue;
        }
        let pid = patches.len();
        let n0 = normals[seed];
        let p0 = m.positions[m.triangles[seed][0] as usize];
        let mut members = vec![seed];
        patch_of[seed] = pid;
        let mut stack = vec![seed];
        while let Some(t) = stack.pop() {
            let tri = m.triangles[t];
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                for &o in edge_tris.get(&(a.min(b), a.max(b))).map(|v| v.as_slice()).unwrap_or(&[]) {
                    if patch_of[o] != usize::MAX || fid(o) != fid(seed) {
                        continue;
                    }
                    let no = normals[o];
                    let coplanar = if n0 == DVec3::ZERO {
                        no == DVec3::ZERO
                    } else {
                        (no == DVec3::ZERO || no.dot(n0) > 1.0 - 1e-8)
                            && m.triangles[o].iter().all(|&v| (m.positions[v as usize] - p0).dot(n0).abs() <= dist_tol)
                    };
                    if coplanar {
                        patch_of[o] = pid;
                        members.push(o);
                        stack.push(o);
                    }
                }
            }
        }
        patches.push(members);
    }
    patches
}

/// Signed area of a loop in the plane frame.
fn loop_area(pts: &[DVec2]) -> f64 {
    let n = pts.len();
    (0..n).map(|i| pts[i].perp_dot(pts[(i + 1) % n])).sum::<f64>() * 0.5
}

fn point_in_poly(p: DVec2, poly: &[DVec2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// Chain the boundary of a patch into loops and split into polygon faces.
pub fn patch_faces(m: &Mesh, tris: &[usize]) -> Vec<PolyFace> {
    let mut normal = DVec3::ZERO;
    for &t in tris {
        let [a, b, c] = m.triangles[t].map(|i| m.positions[i as usize]);
        normal += (b - a).cross(c - a);
    }
    if normal.length_squared() < 1e-300 {
        return Vec::new();
    }
    let normal = normal.normalize();
    let origin = m.positions[m.triangles[tris[0]][0] as usize];
    let plane = Plane::from_normal(origin, normal);
    let mut directed: HashMap<(u32, u32), usize> = HashMap::new();
    for &t in tris {
        let tri = m.triangles[t];
        for k in 0..3 {
            *directed.entry((tri[k], tri[(k + 1) % 3])).or_default() += 1;
        }
    }
    let mut out_edges: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut remaining = 0usize;
    let mut keys: Vec<_> = directed.iter().map(|(k, c)| (*k, *c)).collect();
    keys.sort();
    for ((a, b), c) in keys {
        let back = directed.get(&(b, a)).copied().unwrap_or(0);
        for _ in back..c {
            out_edges.entry(a).or_default().push(b);
            remaining += 1;
        }
    }
    let p2 = |v: u32| plane.to_local(m.positions[v as usize]);
    let mut loops: Vec<Vec<u32>> = Vec::new();
    let mut starts: Vec<u32> = out_edges.keys().copied().collect();
    starts.sort();
    while remaining > 0 {
        let Some(&start) = starts.iter().find(|s| out_edges.get(s).is_some_and(|v| !v.is_empty())) else { break };
        let mut lp = vec![start];
        let mut prev = start;
        let mut cur = out_edges.get_mut(&start).and_then(|v| v.pop()).unwrap_or(start);
        remaining -= 1;
        let mut guard = 0;
        while cur != start && guard < 1_000_000 {
            guard += 1;
            lp.push(cur);
            let Some(cands) = out_edges.get_mut(&cur).filter(|c| !c.is_empty()) else { break };
            let back = p2(prev) - p2(cur);
            let pick = (0..cands.len())
                .min_by(|&i, &j| {
                    let ang = |v: u32| {
                        let d = p2(v) - p2(cur);
                        let a = d.perp_dot(back).atan2(d.dot(back));
                        if a <= 1e-12 { a + std::f64::consts::TAU } else { a }
                    };
                    ang(cands[i]).total_cmp(&ang(cands[j]))
                })
                .unwrap_or(0);
            let nxt = cands.swap_remove(pick);
            remaining -= 1;
            prev = cur;
            cur = nxt;
        }
        if lp.len() >= 3 {
            loops.push(lp);
        }
    }
    // Outer loops (positive area) collect the holes they contain.
    let pts: Vec<Vec<DVec2>> = loops.iter().map(|l| l.iter().map(|&v| p2(v)).collect()).collect();
    let areas: Vec<f64> = pts.iter().map(|p| loop_area(p)).collect();
    let mut faces: Vec<(usize, Vec<usize>)> = (0..loops.len()).filter(|&i| areas[i] > 0.0).map(|i| (i, vec![])).collect();
    for h in (0..loops.len()).filter(|&i| areas[i] <= 0.0) {
        let probe = pts[h][0];
        let owner = faces
            .iter()
            .enumerate()
            .filter(|(_, f)| point_in_poly(probe, &pts[f.0]))
            .min_by(|a, b| areas[a.1 .0].total_cmp(&areas[b.1 .0]))
            .map(|(i, _)| i);
        match owner {
            Some(i) => faces[i].1.push(h),
            None => faces.push((h, vec![])), // orphan: emit as its own face
        }
    }
    faces
        .into_iter()
        .map(|(o, holes)| {
            let mut l = vec![loops[o].clone()];
            l.extend(holes.into_iter().map(|h| loops[h].clone()));
            PolyFace { normal, origin, loops: l }
        })
        .collect()
}
