//! T-junction repair: an open half-edge with vertices lying on its interior
//! is split there (the owning triangle becomes a fan), which reconnects
//! faces whose boundaries were sampled differently. Along curved seams the
//! other side's vertices lie off the chord by up to the chord sag, so a
//! vertex is accepted within `rel` × the segment length (open edges only).

use cad_mesh::Mesh;
use std::collections::{HashMap, HashSet};

pub(crate) fn repair_t_junctions(m: &mut Mesh, tol: f64, rel: f64) {
    for _ in 0..4 {
        let mut half: HashSet<(u32, u32)> = HashSet::new();
        for t in &m.triangles {
            for k in 0..3 {
                half.insert((t[k], t[(k + 1) % 3]));
            }
        }
        let mut open: Vec<(usize, usize)> = Vec::new(); // (triangle, k)
        let mut verts: HashSet<u32> = HashSet::new();
        for (i, t) in m.triangles.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if !half.contains(&(b, a)) {
                    open.push((i, k));
                    verts.insert(a);
                    verts.insert(b);
                }
            }
        }
        if open.is_empty() {
            return;
        }
        let verts: Vec<u32> = verts.into_iter().collect();
        // Splits per triangle: k -> sorted interior vertices.
        let mut splits: HashMap<usize, Vec<(usize, Vec<u32>)>> = HashMap::new();
        for (i, k) in open {
            let t = m.triangles[i];
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let (pa, pb) = (m.positions[a as usize], m.positions[b as usize]);
            let d = pb - pa;
            let l2 = d.length_squared();
            if l2 <= tol * tol {
                continue;
            }
            let lim = tol.max(rel * l2.sqrt());
            let mut on: Vec<(f64, u32)> = verts
                .iter()
                .filter(|&&v| v != a && v != b)
                .filter_map(|&v| {
                    let p = m.positions[v as usize];
                    let s = (p - pa).dot(d) / l2;
                    let ok = s > 1e-9 && s < 1.0 - 1e-9 && (pa + d * s - p).length() <= lim;
                    ok.then_some((s, v))
                })
                .collect();
            if on.is_empty() {
                continue;
            }
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            splits.entry(i).or_default().push((k, on.into_iter().map(|x| x.1).collect()));
        }
        if splits.is_empty() {
            return;
        }
        let mut tris = Vec::with_capacity(m.triangles.len());
        let mut fids = Vec::with_capacity(m.triangles.len());
        for (i, t) in m.triangles.iter().enumerate() {
            let f = m.face_ids[i];
            let Some(list) = splits.get(&i) else {
                tris.push(*t);
                fids.push(f);
                continue;
            };
            // Polygon of the triangle with inserted points, then fan from a
            // corner not adjacent to a split edge where possible.
            let mut poly: Vec<u32> = Vec::new();
            for k in 0..3 {
                poly.push(t[k]);
                if let Some((_, ins)) = list.iter().find(|(kk, _)| *kk == k) {
                    poly.extend(ins);
                }
            }
            let apex = (0..3).find(|&k| list.iter().all(|(kk, _)| *kk != k && (*kk + 1) % 3 != k)).map(|k| t[k]);
            let start = apex.and_then(|a| poly.iter().position(|&v| v == a)).unwrap_or(0);
            let n = poly.len();
            for j in 1..n - 1 {
                tris.push([poly[start], poly[(start + j) % n], poly[(start + j + 1) % n]]);
                fids.push(f);
            }
        }
        m.triangles = tris;
        m.face_ids = fids;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::DVec3;

    #[test]
    fn splits_edge_at_hanging_vertex() {
        // Square split into a big triangle and two small ones sharing a midpoint.
        let p = vec![
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(2.0, 0.0, 0.0),
            DVec3::new(2.0, 2.0, 0.0),
            DVec3::new(0.0, 2.0, 0.0),
            DVec3::new(1.0, 1.0, 0.0),
        ];
        let mut m = Mesh { positions: p, triangles: vec![[0, 1, 2], [0, 4, 3], [4, 2, 3]], face_ids: vec![0; 3] };
        repair_t_junctions(&mut m, 1e-9, 0.0);
        assert_eq!(m.triangles.len(), 4);
        let area: f64 = (0..4).map(|i| {
            let [a, b, c] = m.triangle(i);
            (b - a).cross(c - a).z * 0.5
        }).sum();
        assert!((area - 4.0).abs() < 1e-12);
    }
}
