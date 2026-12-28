//! Remove collinear vertices of degree two from polygon loops (consistently
//! across all faces so that edges keep matching).

use super::patches::PolyFace;
use cad_core::DVec3;
use std::collections::{HashMap, HashSet};

pub fn remove_collinear(faces: &mut [PolyFace], pos: &[DVec3], tol: f64) {
    let mut nbrs: HashMap<u32, HashSet<u32>> = HashMap::new();
    for f in faces.iter() {
        for l in &f.loops {
            let n = l.len();
            for i in 0..n {
                let (a, b) = (l[i], l[(i + 1) % n]);
                nbrs.entry(a).or_default().insert(b);
                nbrs.entry(b).or_default().insert(a);
            }
        }
    }
    let mut cands: Vec<u32> = nbrs
        .iter()
        .filter(|(_, s)| s.len() == 2)
        .filter(|&(&v, s)| {
            let mut it = s.iter();
            let (a, b) = (*it.next().unwrap_or(&v), *it.next().unwrap_or(&v));
            let (pa, pb, pv) = (pos[a as usize], pos[b as usize], pos[v as usize]);
            let d = pb - pa;
            let len = d.length();
            len > 0.0 && d.cross(pv - pa).length() / len <= tol && (pv - pa).dot(d) > 0.0 && (pv - pb).dot(-d) > 0.0
        })
        .map(|(&v, _)| v)
        .collect();
    if cands.is_empty() {
        return;
    }
    cands.sort_unstable();
    // Remove vertices one at a time, only when every loop containing `v` keeps
    // at least 3 vertices, so adjacent faces never desync along shared edges.
    for v in cands {
        let safe_in_all = faces.iter().all(|f| {
            f.loops.iter().all(|l| {
                let count_v = l.iter().filter(|&&x| x == v).count();
                count_v == 0 || l.len() > 2 + count_v
            })
        });
        if safe_in_all {
            for f in faces.iter_mut() {
                for l in f.loops.iter_mut() {
                    l.retain(|&x| x != v);
                }
            }
        }
    }
}
