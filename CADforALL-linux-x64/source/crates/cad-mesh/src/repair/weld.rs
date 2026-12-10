//! Vertex welding by tolerance (grid hashing) and compaction.

use crate::Mesh;
use cad_core::DVec3;
use std::collections::HashMap;

/// Merges vertices closer than `tol` (first occurrence wins), drops
/// triangles that collapse to repeated indices and unused vertices.
pub fn weld(mesh: &Mesh, tol: f64) -> Mesh {
    let (remap, positions) = weld_positions(&mesh.positions, tol);
    let mut m = Mesh { positions, triangles: Vec::new(), face_ids: Vec::new() };
    for (t, &f) in mesh.triangles.iter().zip(&mesh.face_ids) {
        let n = t.map(|v| remap[v as usize]);
        if n[0] != n[1] && n[1] != n[2] && n[0] != n[2] {
            m.triangles.push(n);
            m.face_ids.push(f);
        }
    }
    compact(&m)
}

/// Merges points closer than `tol` (first occurrence wins).
/// Returns (old -> new index map, merged positions).
pub fn weld_positions(pts: &[DVec3], tol: f64) -> (Vec<u32>, Vec<DVec3>) {
    let cell = if tol > 0.0 { tol * 2.0 } else { 1.0 };
    let key = |p: DVec3| -> (i64, i64, i64) {
        ((p.x / cell).floor() as i64, (p.y / cell).floor() as i64, (p.z / cell).floor() as i64)
    };
    let mut grid: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
    let mut out: Vec<DVec3> = Vec::new();
    let mut remap = Vec::with_capacity(pts.len());
    let tol2 = tol * tol;
    for &p in pts {
        let k = key(p);
        let mut found = None;
        'search: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = grid.get(&(k.0 + dx, k.1 + dy, k.2 + dz)) {
                        for &i in list {
                            let d2 = (out[i as usize] - p).length_squared();
                            if d2 <= tol2 {
                                found = Some(i);
                                break 'search;
                            }
                        }
                    }
                }
            }
        }
        let idx = match found {
            Some(i) => i,
            None => {
                out.push(p);
                let i = (out.len() - 1) as u32;
                grid.entry(k).or_default().push(i);
                i
            }
        };
        remap.push(idx);
    }
    (remap, out)
}

/// Removes unused vertices (keeps triangle order).
pub fn compact(mesh: &Mesh) -> Mesh {
    let mut remap = vec![u32::MAX; mesh.positions.len()];
    let mut m = Mesh { positions: Vec::new(), triangles: Vec::with_capacity(mesh.triangles.len()), face_ids: mesh.face_ids.clone() };
    for t in &mesh.triangles {
        let n = t.map(|v| {
            if remap[v as usize] == u32::MAX {
                m.positions.push(mesh.positions[v as usize]);
                remap[v as usize] = (m.positions.len() - 1) as u32;
            }
            remap[v as usize]
        });
        m.triangles.push(n);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::cuboid;

    #[test]
    fn weld_unshared_box() {
        let b = cuboid(DVec3::ZERO, DVec3::ONE);
        // Explode into independent triangles.
        let mut m = Mesh::new();
        for i in 0..b.triangles.len() {
            let base = m.positions.len() as u32;
            m.positions.extend(b.triangle(i).map(|p| p + DVec3::splat(1e-12)));
            m.triangles.push([base, base + 1, base + 2]);
            m.face_ids.push(b.face_ids[i]);
        }
        assert!(!crate::topology::is_closed(&m));
        let w = weld(&m, 1e-9);
        assert_eq!(w.positions.len(), 8);
        assert!(crate::topology::is_closed(&w));
    }
}
