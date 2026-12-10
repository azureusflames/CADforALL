//! Build frame: the printer's axes expressed in model coordinates, and the
//! rotation that brings a build direction to +Z (as two rotations about the
//! world X and Y axes, so it can be written as Transform features).

use cad_core::{DMat4, DVec3};

/// Orthonormal (x, y, up): the bed axes for a build direction. For up = ±Z
/// the bed axes are world X/Y; otherwise X (or Y) projected onto the bed.
pub fn build_axes(up: DVec3) -> (DVec3, DVec3, DVec3) {
    let up = up.normalize();
    let hint = if up.x.abs() < 0.9 { DVec3::X } else { DVec3::Y };
    let x = (hint - up * hint.dot(up)).normalize();
    (x, up.cross(x), up)
}

/// Angles (radians) of a rotation about world X, then about world Y, that
/// maps `up` onto +Z: `R = Ry(beta) · Rx(alpha)`.
pub fn rotation_to_z(up: DVec3) -> (f64, f64) {
    let u = up.normalize();
    let alpha = u.y.atan2(u.z);
    let zp = (u.y * u.y + u.z * u.z).sqrt();
    let beta = (-u.x).atan2(zp);
    (alpha, beta)
}

/// The matrix of [`rotation_to_z`].
pub fn rotation_matrix(up: DVec3) -> DMat4 {
    let (a, b) = rotation_to_z(up);
    DMat4::from_rotation_y(b) * DMat4::from_rotation_x(a)
}
