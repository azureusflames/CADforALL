//! Degenerate triangle removal. Triangles with repeated indices are dropped;
//! zero-area "caps" (a vertex lying on the opposite edge) are removed by
//! flipping their longest edge, which keeps the mesh watertight.

use crate::Mesh;
use std::collections::HashMap;

/// Drops repeated-index triangles, then removes slivers thinner than `tol`.
pub fn remove_degenerate(mesh: &Mesh, tol: f64) -> Mesh {
    let mut m = Mesh { positions: mesh.positions.clone(), triangles: Vec::new(), face_ids: Vec::new() };
    for (i, t) in mesh.triangles.iter().enumerate() {
        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
            m.triangles.push(*t);
            m.face_ids.push(mesh.face_ids.get(i).copied().unwrap_or(0));
        }
    }
    remove_slivers(&m, tol)
}

/// Height of triangle over its longest edge, plus that edge's local index.
fn sliver_info(m: &Mesh, t: usize) -> (f64, usize, f64) {
    let p = m.triangle(t);
    let mut k = 0;
    let mut lmax = 0.0;
    for i in 0..3 {
        let l = (p[(i + 1) % 3] - p[i]).length();
        if l > lmax {
            lmax = l;
            k = i;
        }
    }
    let area2 = (p[1] - p[0]).cross(p[2] - p[0]).length();
    let h = if lmax > 0.0 { area2 / lmax } else { 0.0 };
    let (a, b, c) = (p[k], p[(k + 1) % 3], p[(k + 2) % 3]);
    let s = if lmax > 0.0 { (c - a).dot(b - a) / (lmax * lmax) } else { 0.5 };
    (h, k, s)
}

/// Flips the longest edge of every triangle whose height is below `tol`.
pub fn remove_slivers(mesh: &Mesh, tol: f64) -> Mesh {
    let mut m = mesh.clone();
    for _pass in 0..16 {
        let mut dir: HashMap<(u32, u32), usize> = HashMap::with_capacity(m.triangles.len() * 3);
        for (ti, t) in m.triangles.iter().enumerate() {
            for k in 0..3 {
                dir.insert((t[k], t[(k + 1) % 3]), ti);
            }
        }
        let mut locked = vec![false; m.triangles.len()];
        let mut changed = false;
        for ti in 0..m.triangles.len() {
            if locked[ti] {
                continue;
            }
            let (h, k, s) = sliver_info(&m, ti);
            if h > tol || s <= 0.0 || s >= 1.0 {
                continue;
            }
            let t = m.triangles[ti];
            let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let Some(&ui) = dir.get(&(b, a)) else { continue };
            if locked[ui] || ui == ti {
                continue;
            }
            let u = m.triangles[ui];
            let Some(&d) = u.iter().find(|&&x| x != a && x != b) else { continue };
            if d == c || dir.contains_key(&(c, d)) || dir.contains_key(&(d, c)) {
                continue;
            }
            let (pa, pb, pc, pd) = (m.positions[a as usize], m.positions[b as usize], m.positions[c as usize], m.positions[d as usize]);
            let n_u = (m.positions[u[1] as usize] - m.positions[u[0] as usize])
                .cross(m.positions[u[2] as usize] - m.positions[u[0] as usize])
                .normalize_or_zero();
            let n1 = (pd - pa).cross(pc - pa);
            let n2 = (pb - pd).cross(pc - pd);
            if n_u.length_squared() > 0.5
                && (n1.normalize_or_zero().dot(n_u) < 0.5 || n2.normalize_or_zero().dot(n_u) < 0.5)
            {
                continue;
            }
            let fid = m.face_ids.get(ui).copied().unwrap_or(0);
            m.triangles[ti] = [a, d, c];
            m.triangles[ui] = [d, b, c];
            if ti < m.face_ids.len() {
                m.face_ids[ti] = fid;
            }
            locked[ti] = true;
            locked[ui] = true;
            changed = true;
        }
        if !changed {
            break;
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::DVec3;

    #[test]
    fn cap_is_flipped_away() {
        // Square split so that one triangle is a zero-area cap.
        let positions = vec![
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(2.0, 0.0, 0.0),
            DVec3::new(1.0, 0.0, 0.0), // on edge 0-1
            DVec3::new(1.0, 1.0, 0.0),
            DVec3::new(1.0, -1.0, 0.0),
        ];
        let m = Mesh {
            positions,
            triangles: vec![[0, 1, 2], [1, 0, 3], [0, 2, 4], [2, 1, 4]],
            face_ids: vec![7, 8, 9, 9],
        };
        let before = crate::topology::boundary_edges(&m);
        let r = remove_slivers(&m, 1e-9);
        assert_eq!(crate::topology::boundary_edges(&r), before);
        for i in 0..r.triangles.len() {
            assert!(crate::geom::tri_area(r.triangle(i)[0], r.triangle(i)[1], r.triangle(i)[2]) > 0.1);
        }
    }
}
