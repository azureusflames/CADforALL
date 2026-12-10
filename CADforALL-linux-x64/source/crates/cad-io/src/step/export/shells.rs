//! Split a mesh into connected shells and detect closed shells / voids.

use cad_mesh::Mesh;
use std::collections::HashMap;

pub struct Shell {
    /// Triangle indices of the component.
    pub tris: Vec<usize>,
    /// Every edge used exactly twice in opposite directions.
    pub closed: bool,
    pub volume: f64,
    pub bbox: (cad_core::DVec3, cad_core::DVec3),
}

fn find(p: &mut [usize], mut i: usize) -> usize {
    while p[i] != i {
        p[i] = p[p[i]];
        i = p[i];
    }
    i
}

pub fn split_shells(m: &Mesh) -> Vec<Shell> {
    let nt = m.triangles.len();
    let mut parent: Vec<usize> = (0..nt).collect();
    let mut first: HashMap<(u32, u32), usize> = HashMap::new();
    for (i, t) in m.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let key = (a.min(b), a.max(b));
            match first.get(&key) {
                Some(&j) => {
                    let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                    parent[ri] = rj;
                }
                None => {
                    first.insert(key, i);
                }
            }
        }
    }
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..nt {
        let r = find(&mut parent, i);
        groups.entry(r).or_default().push(i);
    }
    let mut out: Vec<Shell> = groups
        .into_values()
        .map(|tris| {
            let mut directed: HashMap<(u32, u32), i32> = HashMap::new();
            let mut vol = 0.0;
            let mut lo = cad_core::DVec3::splat(f64::INFINITY);
            let mut hi = -lo;
            for &t in &tris {
                let tri = m.triangles[t];
                let [a, b, c] = tri.map(|i| m.positions[i as usize]);
                vol += a.dot(b.cross(c)) / 6.0;
                for p in [a, b, c] {
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
                for k in 0..3 {
                    *directed.entry((tri[k], tri[(k + 1) % 3])).or_default() += 1;
                }
            }
            let closed = directed.iter().all(|(&(a, b), &n)| n == 1 && directed.get(&(b, a)) == Some(&1));
            Shell { tris, closed, volume: vol, bbox: (lo, hi) }
        })
        .collect();
    out.sort_by_key(|s| s.tris[0]);
    out
}

/// For each closed shell with negative volume, the index of the smallest
/// positive closed shell whose bounding box contains it.
pub fn void_owners(shells: &[Shell]) -> Vec<Option<usize>> {
    shells
        .iter()
        .map(|s| {
            if !s.closed || s.volume >= 0.0 {
                return None;
            }
            shells
                .iter()
                .enumerate()
                .filter(|(_, o)| o.closed && o.volume > 0.0)
                .filter(|(_, o)| o.bbox.0.cmple(s.bbox.0).all() && o.bbox.1.cmpge(s.bbox.1).all())
                .min_by(|a, b| a.1.volume.total_cmp(&b.1.volume))
                .map(|(i, _)| i)
        })
        .collect()
}
