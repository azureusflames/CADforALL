//! Re-exported double precision vector math (glam) plus small helpers.

pub use glam::{DMat3, DMat4, DQuat, DVec2, DVec3, DVec4};

/// Returns any unit vector perpendicular to `v` (v must be non-zero).
pub fn any_perpendicular(v: DVec3) -> DVec3 {
    let v = v.normalize();
    let other = if v.x.abs() < 0.9 { DVec3::X } else { DVec3::Y };
    v.cross(other).normalize()
}

/// 2D cross product (z component of the 3D cross product).
#[inline]
pub fn cross2(a: DVec2, b: DVec2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// Signed angle from `a` to `b` in (-pi, pi].
#[inline]
pub fn signed_angle2(a: DVec2, b: DVec2) -> f64 {
    cross2(a, b).atan2(a.dot(b))
}

/// Normalise an angle to [0, 2pi).
#[inline]
pub fn normalize_angle(a: f64) -> f64 {
    a.rem_euclid(std::f64::consts::TAU)
}

/// Linear interpolation.
#[inline]
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
