//! Consistent orientation: neighbours agree, outer shells face outward and
//! nested shells (voids) face inward.

use crate::topology::{connected_components, submesh, EdgeMap};
use crate::Mesh;
use std::collections::VecDeque;

/// Re-orients triangles so neighbours agree, then flips whole closed shells
/// so that their orientation matches their nesting depth.
pub fn orient_consistent(mesh: &Mesh) -> Mesh {
    let mut m = mesh.clone();
    let em = EdgeMap::new(&m);
    let n = m.triangles.len();
    let mut flip = vec![false; n];
    let mut seen = vec![false; n];
    for seed in 0..n {
        if seen[seed] {
            continue;
        }
        seen[seed] = true;
        let mut q = VecDeque::from([seed]);
        while let Some(t) = q.pop_front() {
            let tri = mesh.triangles[t];
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                let uses = em.uses(a, b);
                if uses.len() != 2 {
                    continue;
                }
                for &(u, lk) in uses {
                    let u = u as usize;
                    if u == t || seen[u] {
                        continue;
                    }
                    let same_dir = mesh.triangles[u][lk as usize] == a;
                    flip[u] = flip[t] ^ same_dir;
                    seen[u] = true;
                    q.push_back(u);
                }
            }
        }
    }
    for (t, f) in m.triangles.iter_mut().zip(&flip) {
        if *f {
            t.swap(1, 2);
        }
    }
    fix_shell_signs(&mut m);
    m
}

fn fix_shell_signs(m: &mut Mesh) {
    let comps = connected_components(m);
    let shells: Vec<Mesh> = comps.iter().map(|c| submesh(m, c)).collect();
    for (ci, comp) in comps.iter().enumerate() {
        if !crate::topology::is_closed(&shells[ci]) {
            continue;
        }
        let p = shells[ci].positions[0];
        let depth = shells
            .iter()
            .enumerate()
            .filter(|(j, s)| *j != ci && crate::query::winding_number(s, p).abs() > 0.5)
            .count();
        let want_positive = depth % 2 == 0;
        if (shells[ci].volume() > 0.0) != want_positive {
            for &t in comp {
                m.triangles[t as usize].swap(1, 2);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::cuboid;
    use cad_core::DVec3;

    #[test]
    fn fixes_inverted_and_mixed() {
        let mut m = cuboid(DVec3::ZERO, DVec3::splat(10.0));
        m.triangles[3].swap(1, 2);
        m.triangles[7].swap(0, 1);
        let inner = cuboid(DVec3::splat(2.0), DVec3::splat(3.0)); // should become a void
        m.append(&inner);
        let r = orient_consistent(&m);
        assert!(crate::topology::is_closed(&r));
        assert!((r.volume() - 999.0).abs() < 1e-9);
    }
}
