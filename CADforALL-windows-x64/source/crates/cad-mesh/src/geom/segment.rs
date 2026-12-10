//! Point/segment and segment/segment closest points.

use cad_core::DVec3;

/// Closest point on segment `a`-`b` to `p`: returns (parameter in [0,1], point).
pub fn point_segment(p: DVec3, a: DVec3, b: DVec3) -> (f64, DVec3) {
    let d = b - a;
    let l2 = d.length_squared();
    if l2 == 0.0 {
        return (0.0, a);
    }
    let t = ((p - a).dot(d) / l2).clamp(0.0, 1.0);
    (t, a + d * t)
}

/// Result of [`segment_segment`].
#[derive(Clone, Copy, Debug)]
pub struct SegSeg {
    pub s: f64,
    pub t: f64,
    pub p: DVec3,
    pub q: DVec3,
    /// True if the segments are (nearly) parallel; `s`/`t` are then arbitrary.
    pub parallel: bool,
}

/// Closest points between segments p0-p1 and q0-q1 (Ericson, RTCD 5.1.9).
pub fn segment_segment(p0: DVec3, p1: DVec3, q0: DVec3, q1: DVec3) -> SegSeg {
    let d1 = p1 - p0;
    let d2 = q1 - q0;
    let r = p0 - q0;
    let a = d1.length_squared();
    let e = d2.length_squared();
    let f = d2.dot(r);
    let c = d1.dot(r);
    let b = d1.dot(d2);
    let denom = a * e - b * b;
    let parallel = denom <= 1e-24 * a * e || a == 0.0 || e == 0.0;
    let (s, t) = if a == 0.0 && e == 0.0 {
        (0.0, 0.0)
    } else if a == 0.0 {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else if e == 0.0 {
        ((-c / a).clamp(0.0, 1.0), 0.0)
    } else {
        let mut s = if parallel { 0.0 } else { ((b * f - c * e) / denom).clamp(0.0, 1.0) };
        let mut t = (b * s + f) / e;
        if t < 0.0 {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else if t > 1.0 {
            t = 1.0;
            s = ((b - c) / a).clamp(0.0, 1.0);
        }
        (s, t)
    };
    SegSeg { s, t, p: p0 + d1 * s, q: q0 + d2 * t, parallel }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossing_segments() {
        let r = segment_segment(
            DVec3::new(-1.0, 0.0, 0.0),
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::new(0.0, -1.0, 1.0),
            DVec3::new(0.0, 1.0, 1.0),
        );
        assert!((r.s - 0.5).abs() < 1e-12 && (r.t - 0.5).abs() < 1e-12);
        assert!(((r.p - r.q).length() - 1.0).abs() < 1e-12);
        assert!(!r.parallel);
    }

    #[test]
    fn point_on_segment() {
        let (t, c) = point_segment(DVec3::new(0.5, 1.0, 0.0), DVec3::ZERO, DVec3::X);
        assert!((t - 0.5).abs() < 1e-12 && (c - DVec3::new(0.5, 0.0, 0.0)).length() < 1e-12);
    }
}
