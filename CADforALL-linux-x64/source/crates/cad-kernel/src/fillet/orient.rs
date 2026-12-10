//! Consistent triangle orientation by propagation across shared edges.

use cad_mesh::Mesh;
use std::collections::HashMap;

/// Flip triangles so that every shared edge is traversed in opposite
/// directions by its two triangles (per connected component, starting from
/// the first triangle). The global sign is left to the caller.
pub fn orient_consistently(m: &mut Mesh) {
    let n = m.triangles.len();
    let mut edge_tris: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (i, t) in m.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edge_tris.entry((a.min(b), a.max(b))).or_default().push(i);
        }
    }
    let mut done = vec![false; n];
    for seed in 0..n {
        if done[seed] {
            continue;
        }
        done[seed] = true;
        let mut stack = vec![seed];
        while let Some(i) = stack.pop() {
            let t = m.triangles[i];
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                for &o in &edge_tris[&(a.min(b), a.max(b))] {
                    if done[o] {
                        continue;
                    }
                    let to = m.triangles[o];
                    if (0..3).any(|j| to[j] == a && to[(j + 1) % 3] == b) {
                        m.triangles[o].swap(1, 2);
                    }
                    done[o] = true;
                    stack.push(o);
                }
            }
        }
    }
}
