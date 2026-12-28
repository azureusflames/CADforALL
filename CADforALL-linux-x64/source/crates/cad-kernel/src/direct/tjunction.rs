//! T-junction repair: an open half-edge with vertices lying on its interior
//! is split there (the owning triangle becomes a fan), which reconnects
//! faces whose boundaries were sampled differently. Along curved seams the
//! other side's vertices lie off the chord by up to the chord sag, so a
//! vertex is accepted within `rel` × the segment length (open edges only).

use cad_mesh::Mesh;
use std::collections::{HashMap, HashSet};

fn find_open_edges(m: &Mesh) -> (Vec<(usize, usize)>, Vec<u32>) {
    let mut half: HashSet<(u32, u32)> = HashSet::with_capacity(m.triangles.len() * 3);
    for t in &m.triangles {
        for k in 0..3 {
            half.insert((t[k], t[(k + 1) % 3]));
        }
    }
    let mut open = Vec::new();
    let mut verts = HashSet::new();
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
    (open, verts.into_iter().collect())
}

fn collect_edge_splits(
    m: &Mesh,
    open: &[(usize, usize)],
    verts: &[u32],
    tol: f64,
    rel: f64,
) -> HashMap<usize, Vec<(usize, Vec<u32>)>> {
    let mut splits: HashMap<usize, Vec<(usize, Vec<u32>)>> = HashMap::new();
    for &(i, k) in open {
        let t = m.triangles[i];
        let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        let (pa, pb) = (m.positions[a as usize], m.positions[b as usize]);
        let d = pb - pa;
        let l2 = d.length_squared();
        if l2 <= tol * tol {
            continue;
        }
        let lim = tol.max(rel * l2.sqrt());
        let mut on: Vec<(f64, u32)> = verts
            .iter()
            .filter(|&&v| v != a && v != b && v != c)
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
        on.dedup_by_key(|x| x.1);
        splits.entry(i).or_default().push((k, on.into_iter().map(|x| x.1).collect()));
    }
    splits
}

/// Sequentially split each original edge `(ea, eb)` across its unique owning
/// sub-triangle from the opposite vertex, preventing collinear zero-area fans
/// when 2 or 3 edges of the same triangle are split.
fn subdivide_triangle(t: [u32; 3], list: &[(usize, Vec<u32>)]) -> Vec<[u32; 3]> {
    let mut sub = vec![t];
    for (k, ins) in list {
        let (ea, eb) = (t[*k], t[(*k + 1) % 3]);
        if let Some(pos) = sub.iter().position(|st| (0..3).any(|idx| st[idx] == ea && st[(idx + 1) % 3] == eb)) {
            let st = sub.swap_remove(pos);
            let idx = (0..3).find(|&idx| st[idx] == ea && st[(idx + 1) % 3] == eb).unwrap();
            let opp = st[(idx + 2) % 3];
            let mut chain = Vec::with_capacity(ins.len() + 2);
            chain.push(ea);
            chain.extend_from_slice(ins);
            chain.push(eb);
            for w in chain.windows(2) {
                if w[0] != w[1] && w[0] != opp && w[1] != opp {
                    sub.push([w[0], w[1], opp]);
                }
            }
        }
    }
    sub
}

pub(crate) fn repair_t_junctions(m: &mut Mesh, tol: f64, rel: f64) {
    for _ in 0..4 {
        let (open, verts) = find_open_edges(m);
        if open.is_empty() {
            return;
        }
        let splits = collect_edge_splits(m, &open, &verts, tol, rel);
        if splits.is_empty() {
            return;
        }
        let mut tris = Vec::with_capacity(m.triangles.len());
        let mut fids = Vec::with_capacity(m.triangles.len());
        for (i, t) in m.triangles.iter().enumerate() {
            let f = m.face_ids[i];
            match splits.get(&i) {
                None => {
                    tris.push(*t);
                    fids.push(f);
                }
                Some(list) => {
                    for st in subdivide_triangle(*t, list) {
                        tris.push(st);
                        fids.push(f);
                    }
                }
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
        let area: f64 = (0..4)
            .map(|i| {
                let [a, b, c] = m.triangle(i);
                (b - a).cross(c - a).z * 0.5
            })
            .sum();
        assert!((area - 4.0).abs() < 1e-12);
    }
}
