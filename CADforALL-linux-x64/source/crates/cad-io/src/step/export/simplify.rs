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
    let removable: HashSet<u32> = nbrs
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
    if removable.is_empty() {
        return;
    }
    for f in faces.iter_mut() {
        for l in f.loops.iter_mut() {
            let kept: Vec<u32> = l.iter().copied().filter(|v| !removable.contains(v)).collect();
            if kept.len() >= 3 {
                *l = kept;
            }
        }
    }
}
