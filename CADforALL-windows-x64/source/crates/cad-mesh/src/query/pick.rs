//! Ray picking.

use crate::geom::{ray_triangle, tri_unit_normal};
use crate::{Bvh, Mesh};
use cad_core::DVec3;

/// A ray/mesh hit. `distance` is Euclidean (the direction is normalised).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub triangle: u32,
    pub face_id: u32,
    pub distance: f64,
    pub point: DVec3,
    /// Unit geometric normal of the hit triangle.
    pub normal: DVec3,
}

fn make_hit(mesh: &Mesh, t: u32, origin: DVec3, dir: DVec3, d: f64) -> RayHit {
    let [a, b, c] = mesh.triangle(t as usize);
    RayHit { triangle: t, face_id: mesh.face_ids[t as usize], distance: d, point: origin + dir * d, normal: tri_unit_normal(a, b, c) }
}

/// Closest hit of the ray `origin + t*dir` (t >= 0) with the mesh.
/// `bvh` must have been built from `mesh` (e.g. [`Bvh::from_mesh`]).
pub fn ray_pick(mesh: &Mesh, bvh: &Bvh, origin: DVec3, dir: DVec3) -> Option<RayHit> {
    let dir = dir.normalize_or_zero();
    if dir == DVec3::ZERO {
        return None;
    }
    let (t, d) = bvh.ray_cast(origin, dir, f64::INFINITY, |t, tmax| {
        let [a, b, c] = mesh.triangle(t as usize);
        ray_triangle(origin, dir, a, b, c).map(|h| h.0).filter(|&d| d >= 0.0 && d < tmax)
    })?;
    Some(make_hit(mesh, t, origin, dir, d))
}

/// All hits along the ray, sorted by distance.
pub fn ray_pick_all(mesh: &Mesh, bvh: &Bvh, origin: DVec3, dir: DVec3) -> Vec<RayHit> {
    let dir = dir.normalize_or_zero();
    let mut hits = Vec::new();
    if dir == DVec3::ZERO {
        return hits;
    }
    bvh.ray_visit(origin, dir, f64::INFINITY, |t, tmax| {
        let [a, b, c] = mesh.triangle(t as usize);
        if let Some((d, _, _)) = ray_triangle(origin, dir, a, b, c)
            && d >= 0.0 {
                hits.push(make_hit(mesh, t, origin, dir, d));
            }
        tmax
    });
    hits.sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.triangle.cmp(&b.triangle)));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::cuboid;

    #[test]
    fn pick_box_top() {
        let m = cuboid(DVec3::ZERO, DVec3::ONE);
        let bvh = Bvh::from_mesh(&m);
        let h = ray_pick(&m, &bvh, DVec3::new(0.3, 0.4, 5.0), DVec3::new(0.0, 0.0, -2.0)).unwrap();
        assert!((h.distance - 4.0).abs() < 1e-12);
        assert_eq!(h.face_id, 5);
        assert!((h.normal - DVec3::Z).length() < 1e-12);
        assert!(ray_pick(&m, &bvh, DVec3::new(3.0, 0.4, 5.0), DVec3::NEG_Z).is_none());
        assert_eq!(ray_pick_all(&m, &bvh, DVec3::new(0.3, 0.4, 5.0), DVec3::NEG_Z).len(), 2);
    }
}
