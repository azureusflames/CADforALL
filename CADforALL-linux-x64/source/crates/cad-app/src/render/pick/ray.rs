//! Ray primitives: ray/triangle (Möller–Trumbore), ray/AABB (slab), point/segment in 2D.

use cad_core::DVec3;
use egui::Pos2;

/// Distance along the ray to the triangle (two-sided), if hit.
pub fn ray_triangle(o: DVec3, d: DVec3, a: DVec3, b: DVec3, c: DVec3) -> Option<f64> {
    let e1 = b - a;
    let e2 = c - a;
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-14 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 0.0).then_some(t)
}

/// Entry distance into an AABB (slab test), if hit in front of the origin.
pub fn ray_aabb(o: DVec3, inv_d: DVec3, min: DVec3, max: DVec3) -> Option<f64> {
    let mut tmin = 0.0_f64;
    let mut tmax = f64::INFINITY;
    for axis in 0..3 {
        let inv = inv_d[axis];
        if !inv.is_finite() {
            if o[axis] < min[axis] || o[axis] > max[axis] {
                return None;
            }
        } else {
            let t1 = (min[axis] - o[axis]) * inv;
            let t2 = (max[axis] - o[axis]) * inv;
            tmin = tmin.max(t1.min(t2));
            tmax = tmax.min(t1.max(t2));
            if tmax < tmin {
                return None;
            }
        }
    }
    (tmax >= tmin && tmin.is_finite()).then_some(tmin)
}

/// Distance from `p` to segment ab and the parameter t (0..1) of the closest point.
pub fn point_segment_2d(p: Pos2, a: Pos2, b: Pos2) -> (f32, f32) {
    let ab = b - a;
    let len2 = ab.length_sq();
    let t = if len2 < 1e-9 { 0.0 } else { ((p - a).dot(ab) / len2).clamp(0.0, 1.0) };
    ((a + ab * t - p).length(), t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangle_hit_and_miss() {
        let (a, b, c) = (DVec3::ZERO, DVec3::X, DVec3::Y);
        let t = ray_triangle(DVec3::new(0.2, 0.2, 5.0), DVec3::NEG_Z, a, b, c).unwrap();
        assert!((t - 5.0).abs() < 1e-12);
        assert!(ray_triangle(DVec3::new(0.8, 0.8, 5.0), DVec3::NEG_Z, a, b, c).is_none());
        assert!(ray_triangle(DVec3::new(0.2, 0.2, 5.0), DVec3::Z, a, b, c).is_none());
    }

    #[test]
    fn aabb() {
        let d = DVec3::new(1.0, 1e-30, 1e-30);
        let inv = DVec3::ONE / d;
        assert!(ray_aabb(DVec3::new(-5.0, 0.5, 0.5), inv, DVec3::ZERO, DVec3::ONE).is_some());
        assert!(ray_aabb(DVec3::new(-5.0, 2.5, 0.5), inv, DVec3::ZERO, DVec3::ONE).is_none());
        // Exact zero direction components on box boundary (`0 * inf` must not produce NaN or +inf).
        let inv_axis = DVec3::ONE / DVec3::X;
        assert_eq!(ray_aabb(DVec3::new(-2.0, 0.0, 0.0), inv_axis, DVec3::ZERO, DVec3::ONE), Some(2.0));
        assert_eq!(ray_aabb(DVec3::new(-2.0, 2.0, 0.0), inv_axis, DVec3::ZERO, DVec3::ONE), None);
        assert_eq!(ray_aabb(DVec3::new(-2.0, -2.0, -2.0), DVec3::ONE / DVec3::ZERO, DVec3::ZERO, DVec3::ONE), None);
    }

    #[test]
    fn segment_distance() {
        let (d, t) = point_segment_2d(Pos2::new(5.0, 3.0), Pos2::new(0.0, 0.0), Pos2::new(10.0, 0.0));
        assert!((d - 3.0).abs() < 1e-6 && (t - 0.5).abs() < 1e-6);
    }
}
