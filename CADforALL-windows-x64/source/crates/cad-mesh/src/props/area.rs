//! Per-face-id areas.

use crate::Mesh;
use std::collections::BTreeMap;

/// Total area of the triangles carrying each face id.
pub fn area_by_face_id(mesh: &Mesh) -> BTreeMap<u32, f64> {
    let mut m = BTreeMap::new();
    for i in 0..mesh.triangles.len() {
        let [a, b, c] = mesh.triangle(i);
        *m.entry(mesh.face_ids[i]).or_insert(0.0) += crate::geom::tri_area(a, b, c);
    }
    m
}

/// Area of the triangles with face id `fid`.
pub fn face_area(mesh: &Mesh, fid: u32) -> f64 {
    (0..mesh.triangles.len())
        .filter(|&i| mesh.face_ids[i] == fid)
        .map(|i| {
            let [a, b, c] = mesh.triangle(i);
            crate::geom::tri_area(a, b, c)
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::cuboid;
    use cad_core::DVec3;

    #[test]
    fn box_face_areas() {
        let m = cuboid(DVec3::ZERO, DVec3::new(1.0, 2.0, 3.0));
        let a = area_by_face_id(&m);
        assert!((a[&0] - 6.0).abs() < 1e-12);
        assert!((a[&5] - 2.0).abs() < 1e-12);
        assert!((face_area(&m, 2) - 3.0).abs() < 1e-12);
    }
}
