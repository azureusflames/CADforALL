//! Transform, merge, flip and mirror helpers.

use crate::Mesh;
use cad_core::{DMat4, DVec3, Plane};

/// Translated copy.
pub fn translated(mesh: &Mesh, v: DVec3) -> Mesh {
    mesh.transformed(&DMat4::from_translation(v))
}

/// Uniformly or non-uniformly scaled copy about the origin (orientation is
/// preserved for negative scales).
pub fn scaled(mesh: &Mesh, s: DVec3) -> Mesh {
    mesh.transformed(&DMat4::from_scale(s))
}

/// Copy rotated by `angle` radians about the axis through `origin` along `dir`.
pub fn rotated(mesh: &Mesh, origin: DVec3, dir: DVec3, angle: f64) -> Mesh {
    mesh.transformed(&cad_core::Axis::new(origin, dir).rotation(angle))
}

/// Concatenates meshes (no welding).
pub fn merge(meshes: &[Mesh]) -> Mesh {
    let mut m = Mesh::new();
    for x in meshes {
        m.append(x);
    }
    m
}

/// Reverses the orientation of every triangle in place.
pub fn flip(mesh: &mut Mesh) {
    for t in &mut mesh.triangles {
        t.swap(1, 2);
    }
}

/// Orientation-reversed copy.
pub fn flipped(mesh: &Mesh) -> Mesh {
    let mut m = mesh.clone();
    flip(&mut m);
    m
}

/// Mirror image across `plane` (stays outward oriented).
pub fn mirrored(mesh: &Mesh, plane: &Plane) -> Mesh {
    let n = plane.normal;
    let refl = cad_core::DMat3::IDENTITY - 2.0 * cad_core::DMat3::from_cols(n * n.x, n * n.y, n * n.z);
    let m = DMat4::from_translation(plane.origin)
        * DMat4::from_mat3(refl)
        * DMat4::from_translation(-plane.origin);
    mesh.transformed(&m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::cuboid;

    #[test]
    fn mirror_keeps_positive_volume() {
        let m = cuboid(DVec3::ZERO, DVec3::ONE);
        let r = mirrored(&m, &Plane::YZ);
        assert!((r.volume() - 1.0).abs() < 1e-12);
        assert!((r.bbox().min.x + 1.0).abs() < 1e-12);
        let f = flipped(&m);
        assert!((f.volume() + 1.0).abs() < 1e-12);
        let mg = merge(&[m.clone(), translated(&m, DVec3::X * 3.0)]);
        assert!((mg.volume() - 2.0).abs() < 1e-12);
        assert!((scaled(&m, DVec3::splat(2.0)).volume() - 8.0).abs() < 1e-12);
        let rot = rotated(&m, DVec3::ZERO, DVec3::Z, 1.0);
        assert!((rot.volume() - 1.0).abs() < 1e-12);
    }
}
