//! Closest point on a mesh.

use crate::geom::closest_point_on_triangle;
use crate::{Bvh, Mesh};
use cad_core::DVec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClosestHit {
    pub triangle: u32,
    pub face_id: u32,
    pub point: DVec3,
    pub distance: f64,
}

/// Closest point of the mesh surface to `p` (`bvh` built from `mesh`).
pub fn closest_point(mesh: &Mesh, bvh: &Bvh, p: DVec3) -> Option<ClosestHit> {
    let (t, d2) = bvh.nearest(p, |t| {
        let [a, b, c] = mesh.triangle(t as usize);
        (closest_point_on_triangle(p, a, b, c) - p).length_squared()
    })?;
    let [a, b, c] = mesh.triangle(t as usize);
    Some(ClosestHit {
        triangle: t,
        face_id: mesh.face_ids[t as usize],
        point: closest_point_on_triangle(p, a, b, c),
        distance: d2.sqrt(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::sphere;

    #[test]
    fn closest_on_sphere() {
        let m = sphere(DVec3::ZERO, 1.0, 32, 16);
        let bvh = Bvh::from_mesh(&m);
        let h = closest_point(&m, &bvh, DVec3::new(3.0, 0.1, 0.2)).unwrap();
        assert!((h.distance - (DVec3::new(3.0, 0.1, 0.2).length() - 1.0)).abs() < 0.02);
        // Brute force agreement.
        let p = DVec3::new(0.2, -2.0, 0.7);
        let h = closest_point(&m, &bvh, p).unwrap();
        let best = (0..m.triangles.len())
            .map(|i| {
                let [a, b, c] = m.triangle(i);
                (closest_point_on_triangle(p, a, b, c) - p).length()
            })
            .fold(f64::INFINITY, f64::min);
        assert!((h.distance - best).abs() < 1e-12);
    }
}
