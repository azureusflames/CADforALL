//! Clip a closed mesh by a plane and close the cut with planar caps.

use crate::tess::triangulate_polygon;
use cad_core::{DVec2, Plane};
use cad_mesh::Mesh;
use std::collections::HashMap;

/// Keep the part of `m` on the positive side of `plane` (or the negative
/// side if `positive == false`). Cap triangles get face id `cap_id`.
/// Returns None if nothing remains.
pub(crate) fn clip_closed(m: &Mesh, plane: &Plane, positive: bool, cap_id: u32) -> Option<Mesh> {
    let eps = m.bbox().diagonal() * 1e-9 + 1e-12;
    let sign = if positive { 1.0 } else { -1.0 };
    let d: Vec<f64> = m
        .positions
        .iter()
        .map(|p| {
            let x = plane.signed_distance(*p) * sign;
            if x.abs() < eps { 0.0 } else { x }
        })
        .collect();
    let mut out = Mesh { positions: m.positions.clone(), triangles: Vec::new(), face_ids: Vec::new() };
    let mut cut: HashMap<(u32, u32), u32> = HashMap::new();
    for (ti, t) in m.triangles.iter().enumerate() {
        let dd = [d[t[0] as usize], d[t[1] as usize], d[t[2] as usize]];
        if dd.iter().all(|x| *x >= 0.0) {
            if dd.iter().all(|x| *x == 0.0) {
                // Lies in the plane: keep only if it faces away from the kept side.
                let [a, b, c] = m.triangle(ti);
                if (b - a).cross(c - a).dot(plane.normal) * sign >= 0.0 {
                    continue;
                }
            }
            out.triangles.push(*t);
            out.face_ids.push(m.face_ids[ti]);
            continue;
        }
        if dd.iter().all(|x| *x <= 0.0) {
            continue;
        }
        let mut poly: Vec<u32> = Vec::with_capacity(4);
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let (da, db) = (dd[k], dd[(k + 1) % 3]);
            if da >= 0.0 {
                poly.push(a);
            }
            if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
                let key = (a.min(b), a.max(b));
                let v = *cut.entry(key).or_insert_with(|| {
                    let (pa, pb) = (m.positions[key.0 as usize], m.positions[key.1 as usize]);
                    let (ka, kb) = (d[key.0 as usize], d[key.1 as usize]);
                    let p = pa + (pb - pa) * (ka / (ka - kb));
                    out.positions.push(plane.project(p));
                    (out.positions.len() - 1) as u32
                });
                poly.push(v);
            }
        }
        for k in 1..poly.len().saturating_sub(1) {
            out.triangles.push([poly[0], poly[k], poly[k + 1]]);
            out.face_ids.push(m.face_ids[ti]);
        }
    }
    if out.triangles.is_empty() {
        return None;
    }
    add_caps(&mut out, plane, positive, cap_id);
    Some(out)
}

/// Close boundary loops (assumed planar on `plane`) with CDT caps.
fn add_caps(out: &mut Mesh, plane: &Plane, positive: bool, cap_id: u32) {
    let mut count: HashMap<(u32, u32), i32> = HashMap::new();
    for t in &out.triangles {
        for k in 0..3 {
            *count.entry((t[k], t[(k + 1) % 3])).or_insert(0) += 1;
        }
    }
    // Boundary half-edges a->b; the cap must contain b->a.
    let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&(a, b), _) in count.iter().filter(|(k, _)| !count.contains_key(&(k.1, k.0))) {
        next.entry(b).or_default().push(a);
    }
    let mut loops: Vec<Vec<u32>> = Vec::new();
    let mut starts: Vec<u32> = next.keys().copied().collect();
    starts.sort_unstable();
    for s in starts {
        while let Some(first) = next.get_mut(&s).and_then(|v| v.pop()) {
            let mut lp = vec![s];
            let mut cur = first;
            while cur != s {
                lp.push(cur);
                match next.get_mut(&cur).and_then(|v| v.pop()) {
                    Some(n) => cur = n,
                    None => break,
                }
                if lp.len() > out.positions.len() {
                    break;
                }
            }
            if lp.len() >= 3 {
                loops.push(lp);
            }
        }
    }
    if loops.is_empty() {
        return;
    }
    let polys: Vec<Vec<DVec2>> =
        loops.iter().map(|l| l.iter().map(|&v| plane.to_local(out.positions[v as usize])).collect()).collect();
    let flat: Vec<u32> = loops.iter().flatten().copied().collect();
    for t in triangulate_polygon(&polys) {
        let (a, b, c) = (flat[t[0]], flat[t[1]], flat[t[2]]);
        // CCW in plane coords = normal +n; positive part needs -n.
        if positive { out.triangles.push([a, c, b]) } else { out.triangles.push([a, b, c]) }
        out.face_ids.push(cap_id);
    }
}
