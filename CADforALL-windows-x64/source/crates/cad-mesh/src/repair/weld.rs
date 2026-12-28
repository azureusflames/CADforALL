//! Vertex welding by tolerance (grid hashing) and compaction.

use crate::Mesh;
use cad_core::{DVec3, PointGrid3};

/// Merges vertices closer than `tol` (first occurrence wins), drops
/// triangles that collapse to repeated indices and unused vertices.
pub fn weld(mesh: &Mesh, tol: f64) -> Mesh {
    let (remap, positions) = weld_positions(&mesh.positions, tol);
    let mut m = Mesh { positions, triangles: Vec::new(), face_ids: Vec::new() };
    for (i, t) in mesh.triangles.iter().enumerate() {
        let n = t.map(|v| remap[v as usize]);
        if n[0] != n[1] && n[1] != n[2] && n[0] != n[2] {
            m.triangles.push(n);
            m.face_ids.push(mesh.face_ids.get(i).copied().unwrap_or(0));
        }
    }
    compact(&m)
}

/// Merges points closer than `tol` (first occurrence wins).
/// Returns (old -> new index map, merged positions).
pub fn weld_positions(pts: &[DVec3], tol: f64) -> (Vec<u32>, Vec<DVec3>) {
    let mut grid = PointGrid3::new(tol);
    let mut out: Vec<DVec3> = Vec::new();
    let remap = pts.iter().map(|&p| grid.find_or_insert(&mut out, p)).collect();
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

    #[test]
    fn repair_and_append_preserve_untagged_meshes() {
        let mut a = cuboid(DVec3::ZERO, DVec3::ONE);
        a.face_ids.clear();
        let w = crate::repair::repair(&a, 1e-9);
        assert_eq!(w.triangles.len(), a.triangles.len());
        let b = cuboid(DVec3::new(2.0, 0.0, 0.0), DVec3::new(3.0, 1.0, 1.0));
        let mut combined = a.clone();
        combined.append_with_face_offset(&b, 10);
        assert_eq!(combined.face_ids.len(), combined.triangles.len());
        assert!(combined.face_ids[..a.triangles.len()].iter().all(|&f| f == 0));
        assert!(combined.face_ids[a.triangles.len()..].iter().all(|&f| f >= 10));
    }
}
