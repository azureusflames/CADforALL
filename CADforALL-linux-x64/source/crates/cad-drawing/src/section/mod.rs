//! Plane sections: clip a mesh against a cutting plane and recover the cut loops.

mod hatch;

pub use hatch::hatch_lines;

use crate::geometry::{FeatureEdge, ThreadMark};
use cad_core::{BBox3, DVec3};
use cad_mesh::Mesh;
use std::collections::{HashMap, HashSet};

/// Kept half of a mesh plus the closed loops on the cutting plane.
#[derive(Clone, Debug, Default)]
pub struct CutResult {
    pub kept: Mesh,
    pub loops: Vec<Vec<DVec3>>,
}

/// Keep the part of `mesh` with `(p - origin)·normal ≤ 0`; vertices on the
/// plane count as kept. Cut points on the section plane are welded by 3D
/// position and cancelled mod 2 so unwelded crease seams, on-plane vertices,
/// and grazing ridges produce clean closed section loops.
pub fn cut_mesh(mesh: &Mesh, origin: DVec3, normal: DVec3) -> CutResult {
    let bb = BBox3::from_points(mesh.positions.iter().copied());
    let scale = if bb.is_empty() { 1.0 } else { bb.diagonal().max(1e-6) };
    let plane_eps = 1e-9 * scale;
    let weld_inv = 1.0 / (1e-6 * scale);
    let d: Vec<f64> = mesh
        .positions
        .iter()
        .map(|p| {
            let v = (*p - origin).dot(normal);
            if v.abs() <= plane_eps { 0.0 } else { v }
        })
        .collect();
    let removed = |i: u32| d[i as usize] > 0.0;
    let mut kept = Mesh { positions: mesh.positions.clone(), ..Default::default() };
    let mut cut_edge_v: HashMap<(u32, u32), u32> = HashMap::new();
    let mut loop_pts: Vec<DVec3> = Vec::new();
    let mut loop_weld: HashMap<[i64; 3], u32> = HashMap::new();
    let mut weld_loop_pt = |pt: DVec3| -> u32 {
        let key = [
            (pt.x * weld_inv).round() as i64,
            (pt.y * weld_inv).round() as i64,
            (pt.z * weld_inv).round() as i64,
        ];
        if let Some(&id) = loop_weld.get(&key) {
            return id;
        }
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(&id) = loop_weld.get(&[key[0] + dx, key[1] + dy, key[2] + dz])
                        && (loop_pts[id as usize] - pt).length() <= 1.5 / weld_inv
                    {
                        return id;
                    }
                }
            }
        }
        let id = loop_pts.len() as u32;
        loop_pts.push(pt);
        loop_weld.insert(key, id);
        id
    };
    let mut raw_segments: HashSet<(u32, u32)> = HashSet::new();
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
        let push_poly = |poly: &mut Vec<u32>, v: u32| {
            if poly.last().copied() != Some(v) && poly.first().copied() != Some(v) {
                poly.push(v);
            }
        };
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            if !removed(a) {
                push_poly(&mut poly, a);
            }
            if removed(a) != removed(b) {
                let (da, db) = (d[a as usize], d[b as usize]);
                let (v_kept, pt) = if da == 0.0 {
                    (a, mesh.positions[a as usize])
                } else if db == 0.0 {
                    (b, mesh.positions[b as usize])
                } else {
                    let key = (a.min(b), a.max(b));
                    let v = *cut_edge_v.entry(key).or_insert_with(|| {
                        let (p, q) = (key.0 as usize, key.1 as usize);
                        let s = (d[p] / (d[p] - d[q])).clamp(0.0, 1.0);
                        kept.positions.push(mesh.positions[p] + (mesh.positions[q] - mesh.positions[p]) * s);
                        (kept.positions.len() - 1) as u32
                    });
                    (v, kept.positions[v as usize])
                };
                push_poly(&mut poly, v_kept);
                cuts.push(weld_loop_pt(pt));
            }
        }
        if poly.len() >= 3 {
            for k in 1..poly.len() - 1 {
                kept.triangles.push([poly[0], poly[k], poly[k + 1]]);
                kept.face_ids.push(fid);
            }
        }
        if cuts.len() == 2 && cuts[0] != cuts[1] {
            let seg = (cuts[0].min(cuts[1]), cuts[0].max(cuts[1]));
            if !raw_segments.remove(&seg) {
                raw_segments.insert(seg);
            }
        }
    }
    let mut segments: Vec<(u32, u32)> = raw_segments.into_iter().collect();
    segments.sort_unstable();
    let loops = chain_loops(&segments).into_iter().map(|l| l.iter().map(|&v| loop_pts[v as usize]).collect()).collect();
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

/// Clip cosmetic thread marks to the kept half-space `(p - origin)·normal ≤ 0`.
pub fn clip_threads(threads: &[ThreadMark], origin: DVec3, normal: DVec3) -> Vec<ThreadMark> {
    let eps = 1e-7;
    let mut out = Vec::new();
    for m in threads {
        let len_dir = m.dir.length();
        if len_dir <= 1e-12 || m.length <= 1e-9 {
            continue;
        }
        let dir = m.dir / len_dir;
        let p0 = m.origin;
        let p1 = m.origin + dir * m.length;
        let d0 = (p0 - origin).dot(normal);
        let d1 = (p1 - origin).dot(normal);
        if d0 > eps && d1 > eps {
            continue;
        }
        let (q0, q1) = if d0 > eps {
            let t = (d0 / (d0 - d1)).clamp(0.0, 1.0);
            (p0 + (p1 - p0) * t, p1)
        } else if d1 > eps {
            let t = (d0 / (d0 - d1)).clamp(0.0, 1.0);
            (p0, p0 + (p1 - p0) * t)
        } else {
            (p0, p1)
        };
        let length = (q1 - q0).length();
        if length > 1e-6 {
            out.push(ThreadMark { origin: q0, dir, length, ..*m });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_mesh_closes_loop_across_unwelded_seams_and_on_plane_vertices() {
        // Cube [0, 10]^3 with completely unwelded faces (24 distinct vertices) cut right through a diagonal/vertex plane z = 5
        // and cut along a plane passing directly through vertices (x - y = 0).
        let quads = [
            [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]],
            [[0.0, 0.0, 10.0], [0.0, 10.0, 10.0], [10.0, 10.0, 10.0], [10.0, 0.0, 10.0]],
            [[0.0, 0.0, 0.0], [0.0, 0.0, 10.0], [10.0, 0.0, 10.0], [10.0, 0.0, 0.0]],
            [[10.0, 10.0, 0.0], [10.0, 10.0, 10.0], [0.0, 10.0, 10.0], [0.0, 10.0, 0.0]],
            [[10.0, 0.0, 0.0], [10.0, 0.0, 10.0], [10.0, 10.0, 10.0], [10.0, 10.0, 0.0]],
            [[0.0, 10.0, 0.0], [0.0, 10.0, 10.0], [0.0, 0.0, 10.0], [0.0, 0.0, 0.0]],
        ];
        let mut m = Mesh::default();
        for (fi, q) in quads.iter().enumerate() {
            let base = m.positions.len() as u32;
            m.positions.extend(q.iter().map(|p| DVec3::from_array(*p)));
            m.triangles.push([base, base + 1, base + 2]);
            m.triangles.push([base, base + 2, base + 3]);
            m.face_ids.extend([fi as u32, fi as u32]);
        }
        let res = cut_mesh(&m, DVec3::ZERO, DVec3::new(1.0, -1.0, 0.0).normalize());
        assert_eq!(res.loops.len(), 1, "expected 1 closed loop across unwelded on-plane vertices, got {:?}", res.loops);
        assert!(res.loops[0].len() >= 4);

        // Removed-side thread mark is dropped, crossing thread mark is trimmed.
        let t_removed = ThreadMark { origin: DVec3::new(5.0, 0.0, 8.0), dir: DVec3::Z, surface_radius: 3.0, thin_radius: 2.5, length: 4.0 };
        let t_cross = ThreadMark { origin: DVec3::new(0.0, 0.0, 2.0), dir: DVec3::Z, surface_radius: 3.0, thin_radius: 2.5, length: 6.0 };
        let clipped = clip_threads(&[t_removed, t_cross], DVec3::new(0.0, 0.0, 5.0), DVec3::Z);
        assert_eq!(clipped.len(), 1);
        assert!((clipped[0].length - 3.0).abs() < 1e-6);
    }
}
