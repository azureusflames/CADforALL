//! Extraction of a sub-curve between two normalised parameters.

use super::spline::{knot_param, split_bspline};
use cad_geom::curve2::arc_sweep;
use cad_geom::Curve2;
use std::f64::consts::TAU;

/// Portion of `c` between normalised parameters `t0 < t1` (for circles `t1` may
/// exceed 1 to wrap around). The result keeps the direction of `c`.
pub fn sub_curve(c: &Curve2, t0: f64, t1: f64) -> Curve2 {
    match c {
        Curve2::Line { .. } => Curve2::Line { a: c.point_at(t0), b: c.point_at(t1) },
        Curve2::Circle { center, radius } => {
            Curve2::Arc { center: *center, radius: *radius, start_angle: t0 * TAU, end_angle: t1 * TAU, ccw: true }
        }
        Curve2::Arc { center, radius, start_angle, end_angle, ccw } => {
            let sweep = arc_sweep(*start_angle, *end_angle, *ccw);
            Curve2::Arc {
                center: *center,
                radius: *radius,
                start_angle: start_angle + sweep * t0,
                end_angle: start_angle + sweep * t1,
                ccw: *ccw,
            }
        }
        Curve2::Ellipse { center, major, ratio, start_angle, end_angle } => {
            let d = end_angle - start_angle;
            Curve2::Ellipse {
                center: *center,
                major: *major,
                ratio: *ratio,
                start_angle: start_angle + d * t0,
                end_angle: start_angle + d * t1,
            }
        }
        Curve2::BSpline { .. } => {
            let mut cur = c.clone();
            if t1 < 1.0 - 1e-12
                && let Some((l, _)) = split_bspline(&cur, knot_param(&cur, t1))
            {
                cur = l;
            }
            if t0 > 1e-12 {
                // parameter t0 relative to the remaining [0, t1] piece
                let rel = t0 / t1.max(1e-300);
                if let Some((_, r)) = split_bspline(&cur, knot_param(&cur, rel)) {
                    cur = r;
                }
            }
            cur
        }
    }
}
