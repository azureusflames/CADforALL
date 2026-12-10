//! Triangle helpers: normals, area, closest point, ray intersection, solid angle.

use cad_core::DVec3;

/// Unnormalised normal (twice the area vector).
#[inline]
pub fn tri_normal(a: DVec3, b: DVec3, c: DVec3) -> DVec3 {
    (b - a).cross(c - a)
}

/// Unit normal, or zero for degenerate triangles.
#[inline]
pub fn tri_unit_normal(a: DVec3, b: DVec3, c: DVec3) -> DVec3 {
    tri_normal(a, b, c).normalize_or_zero()
}

#[inline]
pub fn tri_area(a: DVec3, b: DVec3, c: DVec3) -> f64 {
    tri_normal(a, b, c).length() * 0.5
}

/// Closest point on triangle abc to p (Ericson, RTCD 5.1.5).
pub fn closest_point_on_triangle(p: DVec3, a: DVec3, b: DVec3, c: DVec3) -> DVec3 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return a + ab * v;
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return a + ac * w;
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return b + (c - b) * w;
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    a + ab * v + ac * w
}

/// Möller–Trumbore ray/triangle test (both sides). Returns (t, u, v).
pub fn ray_triangle(orig: DVec3, dir: DVec3, a: DVec3, b: DVec3, c: DVec3) -> Option<(f64, f64, f64)> {
    let e1 = b - a;
    let e2 = c - a;
    let pv = dir.cross(e2);
    let det = e1.dot(pv);
    let scale = e1.length_squared().max(e2.length_squared()) * dir.length();
    if det.abs() <= 1e-14 * scale {
        return None;
    }
    let inv = 1.0 / det;
    let tv = orig - a;
    let u = tv.dot(pv) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let qv = tv.cross(e1);
    let v = dir.dot(qv) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    Some((e2.dot(qv) * inv, u, v))
}

/// Signed solid angle of triangle abc seen from p (Van Oosterom & Strackee).
pub fn solid_angle(p: DVec3, a: DVec3, b: DVec3, c: DVec3) -> f64 {
    let (a, b, c) = (a - p, b - p, c - p);
    let (la, lb, lc) = (a.length(), b.length(), c.length());
    let num = a.dot(b.cross(c));
    let den = la * lb * lc + a.dot(b) * lc + a.dot(c) * lb + b.dot(c) * la;
    2.0 * num.atan2(den)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closest_inside_and_corner() {
        let (a, b, c) = (DVec3::ZERO, DVec3::X, DVec3::Y);
        let q = closest_point_on_triangle(DVec3::new(0.2, 0.2, 5.0), a, b, c);
        assert!((q - DVec3::new(0.2, 0.2, 0.0)).length() < 1e-12);
        let q = closest_point_on_triangle(DVec3::new(-1.0, -1.0, 0.0), a, b, c);
        assert!(q.length() < 1e-12);
    }

    #[test]
    fn ray_hits() {
        let h = ray_triangle(DVec3::new(0.2, 0.2, 1.0), DVec3::NEG_Z, DVec3::ZERO, DVec3::X, DVec3::Y);
        assert!((h.unwrap().0 - 1.0).abs() < 1e-12);
    }

    #[test]
    fn solid_angle_of_octant() {
        let w = solid_angle(DVec3::ZERO, DVec3::X * 1e6, DVec3::Y * 1e6, DVec3::Z * 1e6);
        assert!((w - std::f64::consts::PI / 2.0).abs() < 1e-6);
    }
}
