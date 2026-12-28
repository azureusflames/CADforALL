//! 2D curves.

use cad_core::DVec2;
use serde::{Deserialize, Serialize};

/// A bounded 2D curve. Arcs are always counter-clockwise from `start_angle`
/// to `end_angle` (end > start, sweep <= 2pi) unless `ccw == false`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Curve2 {
    Line { a: DVec2, b: DVec2 },
    Arc { center: DVec2, radius: f64, start_angle: f64, end_angle: f64, ccw: bool },
    Circle { center: DVec2, radius: f64 },
    Ellipse { center: DVec2, major: DVec2, ratio: f64, start_angle: f64, end_angle: f64 },
    /// Non-rational or rational B-spline (weights empty = non-rational).
    BSpline { degree: usize, control: Vec<DVec2>, weights: Vec<f64>, knots: Vec<f64> },
}

impl Curve2 {
    /// Start point.
    pub fn start(&self) -> DVec2 {
        self.point_at(0.0)
    }
    /// End point.
    pub fn end(&self) -> DVec2 {
        self.point_at(1.0)
    }
    pub fn is_closed(&self) -> bool {
        matches!(self, Curve2::Circle { .. }) || (self.start() - self.end()).length() < cad_core::LINEAR_TOL
    }

    /// Evaluate at normalised parameter t in [0, 1].
    pub fn point_at(&self, t: f64) -> DVec2 {
        match self {
            Curve2::Line { a, b } => *a + (*b - *a) * t,
            Curve2::Arc { center, radius, start_angle, end_angle, ccw } => {
                let ang = arc_angle(*start_angle, *end_angle, *ccw, t);
                *center + DVec2::new(ang.cos(), ang.sin()) * *radius
            }
            Curve2::Circle { center, radius } => {
                let ang = t * std::f64::consts::TAU;
                *center + DVec2::new(ang.cos(), ang.sin()) * *radius
            }
            Curve2::Ellipse { center, major, ratio, start_angle, end_angle } => {
                let ang = start_angle + (end_angle - start_angle) * t;
                let minor = DVec2::new(-major.y, major.x) * *ratio;
                *center + *major * ang.cos() + minor * ang.sin()
            }
            Curve2::BSpline { degree, control, weights, knots } => {
                let k0 = knots[*degree];
                let k1 = knots[knots.len() - 1 - *degree];
                bspline_eval(*degree, control, weights, knots, k0 + (k1 - k0) * t)
            }
        }
    }

    /// Approximate with a polyline (including both end points) such that
    /// chord deviation <= `tol`.
    pub fn tessellate(&self, tol: f64) -> Vec<DVec2> {
        let n = match self {
            Curve2::Line { .. } => 1,
            Curve2::Arc { radius, start_angle, end_angle, ccw, .. } => {
                let sweep = arc_sweep(*start_angle, *end_angle, *ccw);
                segs_for_arc(*radius, sweep, tol)
            }
            Curve2::Circle { radius, .. } => segs_for_arc(*radius, std::f64::consts::TAU, tol),
            Curve2::Ellipse { major, start_angle, end_angle, .. } => {
                segs_for_arc(major.length(), (end_angle - start_angle).abs(), tol)
            }
            Curve2::BSpline { control, .. } => (control.len() * 8).clamp(8, 512),
        };
        (0..=n).map(|i| self.point_at(i as f64 / n as f64)).collect()
    }

    /// Reverse direction.
    pub fn reversed(&self) -> Curve2 {
        match self {
            Curve2::Line { a, b } => Curve2::Line { a: *b, b: *a },
            Curve2::Arc { center, radius, start_angle, end_angle, ccw } => {
                let full_zero = !*ccw
                    && start_angle.rem_euclid(std::f64::consts::TAU) < 1e-12
                    && end_angle.rem_euclid(std::f64::consts::TAU) < 1e-12;
                if full_zero {
                    Curve2::Circle { center: *center, radius: *radius }
                } else {
                    Curve2::Arc {
                        center: *center,
                        radius: *radius,
                        start_angle: *end_angle,
                        end_angle: *start_angle,
                        ccw: !*ccw,
                    }
                }
            }
            Curve2::Circle { center, radius } => Curve2::Arc {
                center: *center,
                radius: *radius,
                start_angle: 0.0,
                end_angle: 0.0,
                ccw: false,
            },
            Curve2::Ellipse { center, major, ratio, start_angle, end_angle } => Curve2::Ellipse {
                center: *center,
                major: *major,
                ratio: *ratio,
                start_angle: *end_angle,
                end_angle: *start_angle,
            },
            Curve2::BSpline { degree, control, weights, knots } => {
                let mut c = control.clone();
                c.reverse();
                let mut w = weights.clone();
                w.reverse();
                let (k0, k1) = (knots[0], knots[knots.len() - 1]);
                let mut k: Vec<f64> = knots.iter().map(|x| k0 + k1 - x).collect();
                k.reverse();
                Curve2::BSpline { degree: *degree, control: c, weights: w, knots: k }
            }
        }
    }
}

/// Signed sweep of an arc (positive for ccw).
pub fn arc_sweep(start: f64, end: f64, ccw: bool) -> f64 {
    let tau = std::f64::consts::TAU;
    if ccw {
        let mut s = (end - start).rem_euclid(tau);
        if s < 1e-12 { s = tau; }
        s
    } else {
        let mut s = (start - end).rem_euclid(tau);
        if s < 1e-12 { s = tau; }
        -s
    }
}

fn arc_angle(start: f64, end: f64, ccw: bool, t: f64) -> f64 {
    start + arc_sweep(start, end, ccw) * t
}

fn segs_for_arc(radius: f64, sweep: f64, tol: f64) -> usize {
    let tol = tol.max(1e-6);
    let max_ang = if radius > tol { 2.0 * (1.0 - tol / radius).clamp(-1.0, 1.0).acos() } else { 1.0 };
    let max_ang = max_ang.clamp(0.01, 0.5);
    ((sweep.abs() / max_ang).ceil() as usize).clamp(2, 4096)
}

/// De Boor evaluation of a (rational) B-spline.
pub fn bspline_eval(degree: usize, ctrl: &[DVec2], weights: &[f64], knots: &[f64], u: f64) -> DVec2 {
    let n = ctrl.len();
    let mut span = degree;
    while span + 1 < n && u >= knots[span + 1] {
        span += 1;
    }
    let rational = weights.len() == n;
    let mut d: Vec<(DVec2, f64)> = (0..=degree)
        .map(|j| {
            let i = span - degree + j;
            let w = if rational { weights[i] } else { 1.0 };
            (ctrl[i] * w, w)
        })
        .collect();
    for r in 1..=degree {
        for j in (r..=degree).rev() {
            let i = span - degree + j;
            let denom = knots[i + degree + 1 - r] - knots[i];
            let a = if denom.abs() < 1e-14 { 0.0 } else { (u - knots[i]) / denom };
            d[j] = (d[j - 1].0 * (1.0 - a) + d[j].0 * a, d[j - 1].1 * (1.0 - a) + d[j].1 * a);
        }
    }
    d[degree].0 / d[degree].1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_cw_arc_reverse_preserves_nonzero_seam() {
        let c = Curve2::Arc {
            center: DVec2::ZERO,
            radius: 5.0,
            start_angle: std::f64::consts::FRAC_PI_2,
            end_angle: std::f64::consts::FRAC_PI_2,
            ccw: false,
        };
        let r = c.reversed();
        assert!((r.start() - c.end()).length() < 1e-12);
        assert!((r.point_at(0.25) - c.point_at(0.75)).length() < 1e-12);
    }
}
