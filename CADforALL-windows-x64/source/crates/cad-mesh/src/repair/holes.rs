//! Simple hole filling (fan around the loop centroid).

use crate::topology::{boundary_edges, boundary_loops, EdgeMap};
use crate::Mesh;
use cad_core::DVec3;
use std::collections::HashSet;

/// Fills closed boundary loops with at most `max_edges` edges. Triangles take
/// the face id of the triangle adjacent to each boundary edge.
pub fn fill_holes(mesh: &Mesh, max_edges: usize) -> Mesh {
    let mut m = mesh.clone();
    if m.face_ids.len() < m.triangles.len() {
        m.face_ids.resize(m.triangles.len(), 0);
    }
    let em = EdgeMap::new(mesh);
    let bset: HashSet<[u32; 2]> = boundary_edges(mesh).into_iter().collect();
    for lp in boundary_loops(mesh) {
        let n = lp.len();
        if n < 3 || n > max_edges || !bset.contains(&[lp[n - 1], lp[0]]) {
            continue;
        }
        let fid_of = |a: u32, b: u32| {
            em.uses(a, b)
                .first()
                .and_then(|u| mesh.face_ids.get(u.0 as usize).copied())
                .unwrap_or(0)
        };
        if n == 3 {
            m.triangles.push([lp[2], lp[1], lp[0]]);
            m.face_ids.push(fid_of(lp[0], lp[1]));
            continue;
        }
        let c = lp.iter().map(|&v| mesh.positions[v as usize]).sum::<DVec3>() / n as f64;
        m.positions.push(c);
        let ci = (m.positions.len() - 1) as u32;
        for i in 0..n {
            let (a, b) = (lp[i], lp[(i + 1) % n]);
            m.triangles.push([b, a, ci]);
            m.face_ids.push(fid_of(a, b));
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::cylinder;

    #[test]
    fn refills_removed_cap() {
        let full = cylinder(DVec3::ZERO, 1.0, 1.0, 16);
        let mut m = full.clone();
        let keep: Vec<usize> = (0..m.triangles.len()).filter(|&i| m.face_ids[i] != 1).collect();
        m.triangles = keep.iter().map(|&i| full.triangles[i]).collect();
        m.face_ids = keep.iter().map(|&i| full.face_ids[i]).collect();
        assert!(!crate::topology::is_closed(&m));
        let r = fill_holes(&m, 64);
        assert!(crate::topology::is_closed(&r));
        assert!((r.volume() - full.volume()).abs() < 1e-9);
    }
}
