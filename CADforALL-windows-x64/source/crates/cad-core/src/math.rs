//! Re-exported double precision vector math (glam) plus small helpers.

pub use glam::{DMat3, DMat4, DQuat, DVec2, DVec3, DVec4};

/// Returns any unit vector perpendicular to `v` (v must be non-zero).
pub fn any_perpendicular(v: DVec3) -> DVec3 {
    let v = v.normalize();
    let other = if v.x.abs() < 0.9 { DVec3::X } else { DVec3::Y };
    v.cross(other).normalize()
}

/// Right-handed orthonormal `(x, y, z)` basis with `z = normal.normalize()`
/// and `x` projected from `x_hint` (falling back to [`any_perpendicular`]).
pub fn orthonormal_basis_with_hint(normal: DVec3, x_hint: DVec3) -> (DVec3, DVec3, DVec3) {
    let z = normal.normalize();
    let mut x = x_hint - z * x_hint.dot(z);
    if x.length_squared() < 1e-18 {
        x = any_perpendicular(z);
    }
    let x = x.normalize();
    let y = z.cross(x).normalize();
    (x, y, z)
}

/// Right-handed orthonormal `(x, y, z)` basis with `z = normal.normalize()`,
/// preferring world `X` (or `Y` when `z ≈ ±X`) projected onto the plane.
pub fn orthonormal_basis(normal: DVec3) -> (DVec3, DVec3, DVec3) {
    let z = normal.normalize();
    let hint = if z.x.abs() < 0.9 { DVec3::X } else { DVec3::Y };
    orthonormal_basis_with_hint(z, hint)
}

/// 2D cross product (z component of the 3D cross product).
#[inline]
pub fn cross2(a: DVec2, b: DVec2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// Signed area of a closed 2D polygon (positive for counter-clockwise winding).
pub fn polygon_signed_area_2d(poly: &[DVec2]) -> f64 {
    let n = poly.len();
    if n < 3 {
        return 0.0;
    }
    let mut area = 0.0;
    for i in 0..n {
        area += cross2(poly[i], poly[(i + 1) % n]);
    }
    area * 0.5
}

/// Even-odd (crossing-number) point-in-polygon test in 2D.
pub fn point_in_poly(p: DVec2, poly: &[DVec2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// Even-odd point-in-polygon test across multiple closed 2D loops (outer + holes).
pub fn point_in_loops_even_odd(p: DVec2, loops: &[Vec<DVec2>]) -> bool {
    let mut inside = false;
    for l in loops {
        if point_in_poly(p, l) {
            inside = !inside;
        }
    }
    inside
}

/// Closest point parameter `t` in `[0, 1]` and Euclidean distance `(distance, t)`
/// from `p` to 2D line segment `a..=b`.
#[inline]
pub fn point_segment_2d(p: DVec2, a: DVec2, b: DVec2) -> (f64, f64) {
    let ab = b - a;
    let len2 = ab.length_squared();
    let t = if len2 <= 1e-300 { 0.0 } else { ((p - a).dot(ab) / len2).clamp(0.0, 1.0) };
    ((a + ab * t - p).length(), t)
}

/// Euclidean distance from `p` to 2D line segment `a..=b`.
#[inline]
pub fn point_segment_distance_2d(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    point_segment_2d(p, a, b).0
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
