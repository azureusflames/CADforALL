//! Derivatives of curves with respect to the normalised parameter.

use cad_core::{cross2, DVec2};
use cad_geom::curve2::arc_sweep;
use cad_geom::Curve2;
use std::f64::consts::TAU;

/// First derivative d(point)/dt at normalised `t`.
pub fn tangent_at(c: &Curve2, t: f64) -> DVec2 {
    match c {
        Curve2::Line { a, b } => *b - *a,
        Curve2::Circle { radius, .. } => {
            let ang = t * TAU;
            DVec2::new(-ang.sin(), ang.cos()) * radius * TAU
        }
        Curve2::Arc { radius, start_angle, end_angle, ccw, .. } => {
            let sw = arc_sweep(*start_angle, *end_angle, *ccw);
            let ang = start_angle + sw * t;
            DVec2::new(-ang.sin(), ang.cos()) * radius * sw
        }
        Curve2::Ellipse { major, ratio, start_angle, end_angle, .. } => {
            let d = end_angle - start_angle;
            let ang = start_angle + d * t;
            let minor = DVec2::new(-major.y, major.x) * *ratio;
            (-*major * ang.sin() + minor * ang.cos()) * d
        }
        Curve2::BSpline { .. } => {
            let h = 1e-6;
            let (t0, t1) = ((t - h).max(0.0), (t + h).min(1.0));
            (c.point_at(t1) - c.point_at(t0)) / (t1 - t0)
        }
    }
}

/// Signed curvature at `t` (positive when the curve turns left).
pub fn curvature_at(c: &Curve2, t: f64) -> f64 {
    match c {
        Curve2::Line { .. } => 0.0,
        Curve2::Circle { radius, .. } => 1.0 / radius,
        Curve2::Arc { radius, ccw, .. } => {
            if *ccw {
                1.0 / radius
            } else {
                -1.0 / radius
            }
        }
        _ => {
            let h = 1e-4;
            let (ta, tb) = ((t - h).max(0.0), (t + h).min(1.0));
            let tm = 0.5 * (ta + tb);
            let d1 = tangent_at(c, tm);
            let d2 = (tangent_at(c, tb) - tangent_at(c, ta)) / (tb - ta);
            let l = d1.length();
            if l < 1e-300 {
                0.0
            } else {
                cross2(d1, d2) / (l * l * l)
            }
        }
    }
}
