//! Mesh/mesh interference (collision) tests.

use crate::geom::tri_tri_intersect;
use crate::{boolean, BoolOp, Bvh, Mesh, MeshError};

/// True if the surfaces of `a` and `b` touch or cross anywhere.
pub fn surfaces_intersect(a: &Mesh, b: &Mesh) -> bool {
    let (ba, bb) = (Bvh::from_mesh(a), Bvh::from_mesh(b));
    ba.overlapping_pairs(&bb)
        .into_iter()
        .any(|(i, j)| tri_tri_intersect(a.triangle(i as usize), b.triangle(j as usize)))
}

/// True if the closed solids `a` and `b` share any point (touching surfaces,
/// crossing surfaces, or one contained in the other).
pub fn interferes(a: &Mesh, b: &Mesh) -> bool {
    if a.is_empty() || b.is_empty() || !a.bbox().intersects(&b.bbox()) {
        return false;
    }
    if surfaces_intersect(a, b) {
        return true;
    }
    crate::topology::connected_components(a)
        .iter()
        .any(|c| super::point_in_mesh(b, a.positions[a.triangles[c[0] as usize][0] as usize]))
        || crate::topology::connected_components(b)
            .iter()
            .any(|c| super::point_in_mesh(a, b.positions[b.triangles[c[0] as usize][0] as usize]))
}

/// Volume of the overlap of two closed solids (0 if they only touch).
pub fn interference_volume(a: &Mesh, b: &Mesh) -> Result<f64, MeshError> {
    Ok(boolean(a, b, BoolOp::Intersection)?.volume().max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::cuboid;
    use cad_core::DVec3;

    #[test]
    fn interference_cases() {
        let a = cuboid(DVec3::ZERO, DVec3::splat(4.0));
        let inner = cuboid(DVec3::ONE, DVec3::splat(2.0));
        let far = cuboid(DVec3::splat(10.0), DVec3::splat(11.0));
        let touching = cuboid(DVec3::new(4.0, 0.0, 0.0), DVec3::new(5.0, 1.0, 1.0));
        assert!(interferes(&a, &inner));
        assert!(!interferes(&a, &far));
        assert!(interferes(&a, &touching));
        let over = cuboid(DVec3::splat(3.0), DVec3::splat(5.0));
        assert!((interference_volume(&a, &over).unwrap() - 1.0).abs() < 1e-9);
    }
}
