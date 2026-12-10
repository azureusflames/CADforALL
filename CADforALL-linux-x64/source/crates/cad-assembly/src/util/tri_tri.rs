//! Triangle–triangle intersection test (interval overlap on the line of
//! intersection of the two planes). Coplanar or merely touching triangles are
//! treated as *not* interfering, so face-to-face contact is not reported.

use cad_core::DVec3;

type Tri = [DVec3; 3];

fn plane(t: &Tri) -> (DVec3, f64) {
    let n = (t[1] - t[0]).cross(t[2] - t[0]);
    (n, n.dot(t[0]))
}

/// Interval of triangle `t` (signed plane distances `d`) on line direction `dir`.
fn interval(t: &Tri, d: [f64; 3], dir: DVec3, eps: f64) -> Option<(f64, f64)> {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut add = |p: DVec3| {
        let s = p.dot(dir);
        lo = lo.min(s);
        hi = hi.max(s);
    };
    for i in 0..3 {
        let j = (i + 1) % 3;
        if d[i].abs() <= eps {
            add(t[i]);
        }
        if (d[i] > eps && d[j] < -eps) || (d[i] < -eps && d[j] > eps) {
            add(t[i] + (t[j] - t[i]) * (d[i] / (d[i] - d[j])));
        }
    }
    (lo <= hi).then_some((lo, hi))
}

fn separated(d: [f64; 3], eps: f64) -> bool {
    d.iter().all(|v| *v > -eps) || d.iter().all(|v| *v < eps)
}

/// True when the interiors of the triangles properly cross.
pub fn triangles_intersect(a: &Tri, b: &Tri, eps: f64) -> bool {
    let (na, ca) = plane(a);
    let (nb, cb) = plane(b);
    let (la, lb) = (na.length(), nb.length());
    if la < 1e-30 || lb < 1e-30 {
        return false;
    }
    let db = [0, 1, 2].map(|i| (na.dot(b[i]) - ca) / la);
    if separated(db, eps) {
        return false;
    }
    let da = [0, 1, 2].map(|i| (nb.dot(a[i]) - cb) / lb);
    if separated(da, eps) {
        return false;
    }
    let dir = na.cross(nb);
    if dir.length_squared() < 1e-24 * la * la * lb * lb {
        return false; // coplanar: contact, not interference
    }
    let dir = dir.normalize();
    let (Some((a0, a1)), Some((b0, b1))) = (interval(a, da, dir, eps), interval(b, db, dir, eps)) else {
        return false;
    };
    a0.max(b0) < a1.min(b1) - eps
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crossing_and_separate() {
        let a = [DVec3::new(-1.0, -1.0, 0.0), DVec3::new(1.0, -1.0, 0.0), DVec3::new(0.0, 1.0, 0.0)];
        let b = [DVec3::new(0.0, 0.0, -1.0), DVec3::new(0.0, 0.0, 1.0), DVec3::new(0.0, 2.0, 0.5)];
        assert!(triangles_intersect(&a, &b, 1e-9));
        let c = b.map(|p| p + DVec3::X * 5.0);
        assert!(!triangles_intersect(&a, &c, 1e-9));
        assert!(!triangles_intersect(&a, &a, 1e-9));
    }
}
