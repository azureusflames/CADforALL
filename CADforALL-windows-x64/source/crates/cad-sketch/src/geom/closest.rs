//! Closest point on a curve.

use cad_core::DVec2;
use cad_geom::curve2::arc_sweep;
use cad_geom::Curve2;
use std::f64::consts::TAU;

/// Result of a closest-point query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClosestPoint {
    /// Normalised parameter on the curve.
    pub t: f64,
    pub point: DVec2,
    pub distance: f64,
}

fn make(c: &Curve2, t: f64, p: DVec2) -> ClosestPoint {
    let point = c.point_at(t);
    ClosestPoint { t, point, distance: (point - p).length() }
}

/// Closest point on the (bounded) curve to `p`.
pub fn closest_point(c: &Curve2, p: DVec2) -> ClosestPoint {
    match c {
        Curve2::Line { a, b } => {
            let d = *b - *a;
            let l2 = d.length_squared();
            let t = if l2 < 1e-300 { 0.0 } else { ((p - *a).dot(d) / l2).clamp(0.0, 1.0) };
            make(c, t, p)
        }
        Curve2::Circle { center, .. } => {
            let d = p - *center;
            make(c, d.y.atan2(d.x).rem_euclid(TAU) / TAU, p)
        }
        Curve2::Arc { center, start_angle, end_angle, ccw, .. } => {
            let sw = arc_sweep(*start_angle, *end_angle, *ccw);
            let d = p - *center;
            let ang = d.y.atan2(d.x);
            let off = if sw > 0.0 { (ang - start_angle).rem_euclid(TAU) } else { (start_angle - ang).rem_euclid(TAU) };
            let t = off / sw.abs();
            if t <= 1.0 {
                return make(c, t, p);
            }
            // outside the sweep: nearer end point
            let (s, e) = (make(c, 0.0, p), make(c, 1.0, p));
            if s.distance <= e.distance { s } else { e }
        }
        _ => closest_sampled(c, p),
    }
}

/// Sampling followed by golden-section refinement (ellipses, splines).
fn closest_sampled(c: &Curve2, p: DVec2) -> ClosestPoint {
    let n = 128;
    let mut best = 0;
    let mut bd = f64::MAX;
    for i in 0..=n {
        let d = (c.point_at(i as f64 / n as f64) - p).length_squared();
        if d < bd {
            bd = d;
            best = i;
        }
    }
    let (mut lo, mut hi) = (((best as f64) - 1.0).max(0.0) / n as f64, ((best as f64) + 1.0).min(n as f64) / n as f64);
    let f = |t: f64| (c.point_at(t) - p).length_squared();
    let g = 0.618_033_988_749_895;
    for _ in 0..60 {
        let m1 = hi - g * (hi - lo);
        let m2 = lo + g * (hi - lo);
        if f(m1) < f(m2) {
            hi = m2;
        } else {
            lo = m1;
        }
    }
    make(c, 0.5 * (lo + hi), p)
}
