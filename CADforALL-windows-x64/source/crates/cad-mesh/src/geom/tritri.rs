//! Boolean triangle/triangle intersection test (used for interference checks).

use cad_core::{DVec2, DVec3};
use robust::{orient2d, orient3d, Coord, Coord3D};

fn c3(p: DVec3) -> Coord3D<f64> {
    Coord3D { x: p.x, y: p.y, z: p.z }
}
fn c2(p: DVec2) -> Coord<f64> {
    Coord { x: p.x, y: p.y }
}

fn sign(x: f64) -> i32 {
    if x > 0.0 { 1 } else if x < 0.0 { -1 } else { 0 }
}

/// Exact-predicate test whether two triangles intersect (touching counts).
pub fn tri_tri_intersect(a: [DVec3; 3], b: [DVec3; 3]) -> bool {
    let sb = b.map(|p| sign(orient3d(c3(a[0]), c3(a[1]), c3(a[2]), c3(p))));
    if sb.iter().all(|&s| s > 0) || sb.iter().all(|&s| s < 0) {
        return false;
    }
    let sa = a.map(|p| sign(orient3d(c3(b[0]), c3(b[1]), c3(b[2]), c3(p))));
    if sa.iter().all(|&s| s > 0) || sa.iter().all(|&s| s < 0) {
        return false;
    }
    let na = (a[1] - a[0]).cross(a[2] - a[0]);
    let nb = (b[1] - b[0]).cross(b[2] - b[0]);
    if sb.iter().all(|&s| s == 0) && sa.iter().all(|&s| s == 0) {
        let n = if na.length_squared() >= nb.length_squared() { na } else { nb };
        if n.length_squared() > 0.0 {
            return coplanar_with_normal(a, b, n);
        }
        return degenerate_both(a, b);
    }
    if sb.iter().all(|&s| s == 0) {
        if na.length_squared() > 0.0 {
            return coplanar_with_normal(a, b, na);
        }
        return degenerate_pierce(b, nb, a, sa);
    }
    if sa.iter().all(|&s| s == 0) {
        if nb.length_squared() > 0.0 {
            return coplanar_with_normal(a, b, nb);
        }
        // Degenerate (collinear/point) `b` crossing non-degenerate `a`'s plane.
        return degenerate_pierce(a, na, b, sb);
    }
    // Non-coplanar: intervals of both triangles on the plane-plane line.
    let d = na.cross(nb);
    if d.length_squared() == 0.0 {
        let n = if na.length_squared() >= nb.length_squared() { na } else { nb };
        return coplanar_with_normal(a, b, n);
    }
    let (Some(ia), Some(ib)) = (interval(a, sa, b, d), interval(b, sb, a, d)) else {
        return false;
    };
    let tol = 1e-12 * (d.length() * span(a, b)).max(f64::MIN_POSITIVE);
    ia.0 <= ib.1 + tol && ib.0 <= ia.1 + tol
}

fn span(a: [DVec3; 3], b: [DVec3; 3]) -> f64 {
    let mut m: f64 = 0.0;
    for p in a.iter().chain(b.iter()) {
        m = m.max(p.abs().max_element());
    }
    m.max(1.0)
}

fn interval(t: [DVec3; 3], s: [i32; 3], other: [DVec3; 3], d: DVec3) -> Option<(f64, f64)> {
    let n = (other[1] - other[0]).cross(other[2] - other[0]);
    let dist = |p: DVec3| n.dot(p - other[0]);
    let mut vals = Vec::with_capacity(3);
    for i in 0..3 {
        if s[i] == 0 {
            vals.push(d.dot(t[i]));
        }
        let j = (i + 1) % 3;
        if s[i] * s[j] < 0 {
            let (di, dj) = (dist(t[i]), dist(t[j]));
            let denom = di - dj;
            let u = if denom.abs() > 0.0 { (di / denom).clamp(0.0, 1.0) } else { 0.5 };
            let p = t[i] + (t[j] - t[i]) * u;
            vals.push(d.dot(p));
        }
    }
    let lo = vals.iter().cloned().fold(f64::INFINITY, f64::min);
    let hi = vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    (lo <= hi).then_some((lo, hi))
}

fn degenerate_pierce(tri: [DVec3; 3], n: DVec3, deg: [DVec3; 3], s: [i32; 3]) -> bool {
    if n.length_squared() == 0.0 {
        return false;
    }
    let pr = super::Proj2::from_normal(n);
    let t2 = tri.map(|p| pr.apply(p));
    let dist = |p: DVec3| n.dot(p - tri[0]);
    let mut pts = Vec::with_capacity(3);
    for i in 0..3 {
        if s[i] == 0 {
            pts.push(pr.apply(deg[i]));
        }
        let j = (i + 1) % 3;
        if s[i] * s[j] < 0 {
            let (di, dj) = (dist(deg[i]), dist(deg[j]));
            let denom = di - dj;
            let u = if denom.abs() > 0.0 { (di / denom).clamp(0.0, 1.0) } else { 0.5 };
            pts.push(pr.apply(deg[i] + (deg[j] - deg[i]) * u));
        }
    }
    pts.iter().any(|&p| point_in_tri_2d(p, t2))
        || (pts.len() >= 2 && (0..3).any(|k| seg_seg_2d(pts[0], pts[1], t2[k], t2[(k + 1) % 3])))
}

fn seg_seg_3d_dist2(p0: DVec3, p1: DVec3, q0: DVec3, q1: DVec3) -> f64 {
    let u = p1 - p0;
    let v = q1 - q0;
    let w = p0 - q0;
    let (a, b, c, d, e) = (u.dot(u), u.dot(v), v.dot(v), u.dot(w), v.dot(w));
    let denom = a * c - b * b;
    let (mut sc, mut tc) = if denom <= 1e-24 * (a * c).max(1.0) {
        (0.0, if c > 0.0 { (e / c).clamp(0.0, 1.0) } else { 0.0 })
    } else {
        (((b * e - c * d) / denom).clamp(0.0, 1.0), ((a * e - b * d) / denom).clamp(0.0, 1.0))
    };
    // Re-project clamped endpoints so both segments stay inside [0, 1].
    if c > 0.0 {
        tc = ((p0 + u * sc - q0).dot(v) / c).clamp(0.0, 1.0);
    }
    if a > 0.0 {
        sc = ((q0 + v * tc - p0).dot(u) / a).clamp(0.0, 1.0);
    }
    ((p0 + u * sc) - (q0 + v * tc)).length_squared()
}

fn degenerate_both(a: [DVec3; 3], b: [DVec3; 3]) -> bool {
    let tol = 1e-12 * span(a, b);
    let tol2 = tol * tol;
    for i in 0..3 {
        for j in 0..3 {
            if seg_seg_3d_dist2(a[i], a[(i + 1) % 3], b[j], b[(j + 1) % 3]) <= tol2 {
                return true;
            }
        }
    }
    false
}

fn coplanar_with_normal(a: [DVec3; 3], b: [DVec3; 3], n: DVec3) -> bool {
    let pr = super::Proj2::from_normal(n);
    let a2 = a.map(|p| pr.apply(p));
    let b2 = b.map(|p| pr.apply(p));
    for i in 0..3 {
        for j in 0..3 {
            if seg_seg_2d(a2[i], a2[(i + 1) % 3], b2[j], b2[(j + 1) % 3]) {
                return true;
            }
        }
    }
    point_in_tri_2d(a2[0], b2) || point_in_tri_2d(b2[0], a2)
}

fn seg_seg_2d(p0: DVec2, p1: DVec2, q0: DVec2, q1: DVec2) -> bool {
    let o1 = sign(orient2d(c2(p0), c2(p1), c2(q0)));
    let o2 = sign(orient2d(c2(p0), c2(p1), c2(q1)));
    let o3 = sign(orient2d(c2(q0), c2(q1), c2(p0)));
    let o4 = sign(orient2d(c2(q0), c2(q1), c2(p1)));
    if o1 * o2 < 0 && o3 * o4 < 0 {
        return true;
    }
    let on = |a: DVec2, b: DVec2, p: DVec2, o: i32| {
        o == 0 && p.x >= a.x.min(b.x) && p.x <= a.x.max(b.x) && p.y >= a.y.min(b.y) && p.y <= a.y.max(b.y)
    };
    on(p0, p1, q0, o1) || on(p0, p1, q1, o2) || on(q0, q1, p0, o3) || on(q0, q1, p1, o4)
}

fn point_in_tri_2d(p: DVec2, t: [DVec2; 3]) -> bool {
    let s: Vec<i32> = (0..3).map(|i| sign(orient2d(c2(t[i]), c2(t[(i + 1) % 3]), c2(p)))).collect();
    s.iter().all(|&x| x >= 0) || s.iter().all(|&x| x <= 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [DVec3; 3] {
        [DVec3::from(a), DVec3::from(b), DVec3::from(c)]
    }

    #[test]
    fn crossing_and_separate() {
        let a = t([0., 0., 0.], [2., 0., 0.], [0., 2., 0.]);
        let b = t([0.5, 0.5, -1.], [0.5, 0.5, 1.], [1.5, -1., 0.2]);
        assert!(tri_tri_intersect(a, b));
        let c = t([0., 0., 1.], [2., 0., 1.], [0., 2., 1.]);
        assert!(!tri_tri_intersect(a, c));
    }

    #[test]
    fn coplanar_overlap() {
        let a = t([0., 0., 0.], [2., 0., 0.], [0., 2., 0.]);
        let b = t([0.5, 0.5, 0.], [3., 0.5, 0.], [0.5, 3., 0.]);
        assert!(tri_tri_intersect(a, b));
        let c = t([5., 5., 0.], [6., 5., 0.], [5., 6., 0.]);
        assert!(!tri_tri_intersect(a, c));
    }

    #[test]
    fn degenerate_triangle_symmetry() {
        let col = t([10., 0.5, -1.], [10., 0.5, 1.], [10., 0.5, 0.]);
        let tri = t([0., 0., 0.], [2., 0., 0.], [0., 2., 0.]);
        assert!(!tri_tri_intersect(tri, col));
        assert!(!tri_tri_intersect(col, tri));
        let col2 = t([0., 0.5, -1.], [0., 0.5, 1.], [0., 0.5, 0.]);
        assert!(!tri_tri_intersect(col, col2));
        let col3 = t([10., 0., 0.], [10., 1., 0.], [10., 0.5, 0.]);
        assert!(tri_tri_intersect(col, col3));
    }
}
