//! Bounded 3D curves: line, circular arc/circle, ellipse, B-spline, polyline.
//!
//! All curves are evaluated with a normalised parameter `t` in `[0, 1]`.

use crate::curve2::{arc_sweep, Curve2};
use crate::nurbs::NurbsCurve3;
use crate::sampling::segments_for_arc;
use cad_core::{DMat4, DVec3, Plane};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Curve3 {
    Line { a: DVec3, b: DVec3 },
    /// Circular arc around `normal` (right-handed), starting at
    /// `center + x_dir * radius`, sweeping `sweep` radians (may be negative;
    /// `|sweep| = 2pi` is a full circle).
    Arc { center: DVec3, normal: DVec3, x_dir: DVec3, radius: f64, sweep: f64 },
    /// `center + major cos(a) + minor sin(a)`, a from `start` to `end`.
    Ellipse { center: DVec3, major: DVec3, minor: DVec3, start: f64, end: f64 },
    BSpline(NurbsCurve3),
    Polyline(Vec<DVec3>),
}

impl Curve3 {
    /// Full circle.
    pub fn circle(center: DVec3, normal: DVec3, radius: f64) -> Curve3 {
        let n = normal.normalize();
        Curve3::Arc { center, normal: n, x_dir: cad_core::any_perpendicular(n), radius, sweep: TAU }
    }

    /// Map a sketch curve into 3D on `plane`.
    pub fn from_curve2_on_plane(c: &Curve2, plane: &Plane) -> Curve3 {
        let w = |p| plane.to_world(p);
        let v = |d: cad_core::DVec2| plane.x_dir * d.x + plane.y_dir * d.y;
        match c {
            Curve2::Line { a, b } => Curve3::Line { a: w(*a), b: w(*b) },
            Curve2::Arc { center, radius, start_angle, end_angle, ccw } => Curve3::Arc {
                center: w(*center),
                normal: plane.normal,
                x_dir: v(cad_core::DVec2::new(start_angle.cos(), start_angle.sin())),
                radius: *radius,
                sweep: arc_sweep(*start_angle, *end_angle, *ccw),
            },
            Curve2::Circle { center, radius } => Curve3::Arc {
                center: w(*center),
                normal: plane.normal,
                x_dir: plane.x_dir,
                radius: *radius,
                sweep: TAU,
            },
            Curve2::Ellipse { center, major, ratio, start_angle, end_angle } => Curve3::Ellipse {
                center: w(*center),
                major: v(*major),
                minor: v(cad_core::DVec2::new(-major.y, major.x) * *ratio),
                start: *start_angle,
                end: *end_angle,
            },
            Curve2::BSpline { degree, control, weights, knots } => Curve3::BSpline(NurbsCurve3 {
                degree: *degree,
                control: control.iter().map(|p| w(*p)).collect(),
                weights: weights.clone(),
                knots: knots.clone(),
            }),
        }
    }

    pub fn point_at(&self, t: f64) -> DVec3 {
        match self {
            Curve3::Line { a, b } => a.lerp(*b, t),
            Curve3::Arc { center, normal, x_dir, radius, sweep } => {
                let ang = sweep * t;
                let y = normal.cross(*x_dir);
                *center + (*x_dir * ang.cos() + y * ang.sin()) * *radius
            }
            Curve3::Ellipse { center, major, minor, start, end } => {
                let ang = start + (end - start) * t;
                *center + *major * ang.cos() + *minor * ang.sin()
            }
            Curve3::BSpline(c) => c.eval_normalized(t.clamp(0.0, 1.0)),
            Curve3::Polyline(p) => polyline_at(p, t),
        }
    }

    /// Derivative with respect to the normalised parameter.
    pub fn derivative_at(&self, t: f64) -> DVec3 {
        match self {
            Curve3::Line { a, b } => *b - *a,
            Curve3::Arc { normal, x_dir, radius, sweep, .. } => {
                let ang = sweep * t;
                let y = normal.cross(*x_dir);
                (-*x_dir * ang.sin() + y * ang.cos()) * (*radius * *sweep)
            }
            Curve3::Ellipse { major, minor, start, end, .. } => {
                let ang = start + (end - start) * t;
                (-*major * ang.sin() + *minor * ang.cos()) * (end - start)
            }
            Curve3::BSpline(c) => {
                let (a, b) = c.domain();
                c.derivs(a + (b - a) * t.clamp(0.0, 1.0), 1)[1] * (b - a)
            }
            Curve3::Polyline(p) => {
                let h = 1e-6;
                let (t0, t1) = ((t - h).max(0.0), (t + h).min(1.0));
                let dt = t1 - t0;
                if dt > 0.0 { (polyline_at(p, t1) - polyline_at(p, t0)) / dt } else { DVec3::ZERO }
            }
        }
    }

    /// Unit tangent (zero vector for degenerate curves).
    pub fn tangent_at(&self, t: f64) -> DVec3 {
        if let Curve3::Polyline(p) = self {
            return polyline_tangent(p, t);
        }
        self.derivative_at(t).normalize_or_zero()
    }

    pub fn start(&self) -> DVec3 {
        self.point_at(0.0)
    }
    pub fn end(&self) -> DVec3 {
        self.point_at(1.0)
    }
    pub fn is_closed(&self) -> bool {
        (self.start() - self.end()).length() < cad_core::LINEAR_TOL
    }

    /// Polyline approximation (both end points included) with chord error
    /// <= `chord_tol` and turning angle per segment <= `angle_tol`.
    pub fn tessellate(&self, chord_tol: f64, angle_tol: f64) -> Vec<DVec3> {
        let n = match self {
            Curve3::Line { .. } => 1,
            Curve3::Polyline(p) => return p.clone(),
            Curve3::Arc { radius, sweep, .. } => segments_for_arc(*radius, *sweep, chord_tol, angle_tol),
            Curve3::Ellipse { major, minor, start, end, .. } => {
                segments_for_arc(major.length().max(minor.length()), end - start, chord_tol, angle_tol)
            }
            Curve3::BSpline(c) => (c.control.len() * 8).clamp(8, 512),
        };
        (0..=n).map(|i| self.point_at(i as f64 / n as f64)).collect()
    }

    pub fn length(&self) -> f64 {
        match self {
            Curve3::Line { a, b } => (*b - *a).length(),
            Curve3::Arc { radius, sweep, .. } => radius * sweep.abs(),
            _ => polyline_length(&self.tessellate(1e-4, 0.02)),
        }
    }

    /// Normalised parameter of the closest point on the curve to `p`.
    pub fn closest_param(&self, p: DVec3) -> f64 {
        let n = match self {
            Curve3::Line { a, b } => {
                let d = *b - *a;
                return ((p - *a).dot(d) / d.length_squared().max(1e-300)).clamp(0.0, 1.0);
            }
            Curve3::Polyline(pts) => {
                if pts.len() < 2 {
                    return 0.0;
                }
                (pts.len() - 1) * 4
            }
            _ => 64,
        };
        let mut best = (f64::INFINITY, 0.0);
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let d = (self.point_at(t) - p).length_squared();
            if d < best.0 {
                best = (d, t);
            }
        }
        // Newton refinement on f(t) = (C(t) - p) . C'(t).
        let mut t = best.1;
        for _ in 0..20 {
            let c = self.point_at(t) - p;
            let d1 = self.derivative_at(t);
            let h = 1e-5;
            let (t0, t1) = ((t - h).max(0.0), (t + h).min(1.0));
            let dt = (t1 - t0).max(1e-300);
            let d2 = (self.derivative_at(t1) - self.derivative_at(t0)) / dt;
            let f = c.dot(d1);
            let df = d1.length_squared() + c.dot(d2);
            if df.abs() < 1e-300 {
                break;
            }
            let nt = (t - f / df).clamp(0.0, 1.0);
            if (nt - t).abs() < 1e-14 {
                t = nt;
                break;
            }
            t = nt;
        }
        if (self.point_at(t) - p).length_squared() <= best.0 { t } else { best.1 }
    }

    pub fn closest_point(&self, p: DVec3) -> DVec3 {
        self.point_at(self.closest_param(p))
    }

    pub fn reversed(&self) -> Curve3 {
        match self {
            Curve3::Line { a, b } => Curve3::Line { a: *b, b: *a },
            Curve3::Arc { center, normal, x_dir, radius, sweep } => {
                let e = self.end();
                let xd = (e - *center).try_normalize().unwrap_or(*x_dir);
                Curve3::Arc { center: *center, normal: *normal, x_dir: xd, radius: *radius, sweep: -sweep }
            }
            Curve3::Ellipse { center, major, minor, start, end } => {
                Curve3::Ellipse { center: *center, major: *major, minor: *minor, start: *end, end: *start }
            }
            Curve3::BSpline(c) => Curve3::BSpline(c.reversed()),
            Curve3::Polyline(p) => Curve3::Polyline(p.iter().rev().copied().collect()),
        }
    }

    pub fn transformed(&self, m: &DMat4) -> Curve3 {
        let tp = |p: &DVec3| m.transform_point3(*p);
        let tv = |v: &DVec3| m.transform_vector3(*v);
        match self {
            Curve3::Line { a, b } => Curve3::Line { a: tp(a), b: tp(b) },
            Curve3::Arc { center, normal, x_dir, radius, sweep } => {
                let x = tv(x_dir);
                let y = tv(&normal.cross(*x_dir));
                let (lx, ly) = (x.length(), y.length());
                let max_l = lx.max(ly);
                if max_l <= 1e-30 {
                    return Curve3::Arc { center: tp(center), normal: *normal, x_dir: *x_dir, radius: 0.0, sweep: *sweep };
                }
                if (lx - ly).abs() > 1e-9 * max_l || x.dot(y).abs() > 1e-9 * lx * ly {
                    return Curve3::Ellipse {
                        center: tp(center),
                        major: x * *radius,
                        minor: y * *radius,
                        start: 0.0,
                        end: *sweep,
                    };
                }
                let n = x.cross(y).try_normalize().unwrap_or(*normal);
                Curve3::Arc { center: tp(center), normal: n, x_dir: x / lx, radius: radius * lx, sweep: *sweep }
            }
            Curve3::Ellipse { center, major, minor, start, end } => {
                Curve3::Ellipse { center: tp(center), major: tv(major), minor: tv(minor), start: *start, end: *end }
            }
            Curve3::BSpline(c) => Curve3::BSpline(c.transformed(m)),
            Curve3::Polyline(p) => Curve3::Polyline(p.iter().map(tp).collect()),
        }
    }
}

pub fn polyline_length(p: &[DVec3]) -> f64 {
    p.windows(2).map(|w| (w[1] - w[0]).length()).sum()
}

fn polyline_locate(p: &[DVec3], t: f64) -> (usize, f64) {
    let total = polyline_length(p);
    if p.len() < 2 || total <= 0.0 {
        return (0, 0.0);
    }
    let target = t.clamp(0.0, 1.0) * total;
    let mut acc = 0.0;
    for i in 0..p.len() - 1 {
        let l = (p[i + 1] - p[i]).length();
        if acc + l >= target || i == p.len() - 2 {
            let f = if l > 0.0 { ((target - acc) / l).clamp(0.0, 1.0) } else { 0.0 };
            return (i, f);
        }
        acc += l;
    }
    (p.len() - 2, 1.0)
}

fn polyline_at(p: &[DVec3], t: f64) -> DVec3 {
    if p.is_empty() {
        return DVec3::ZERO;
    }
    if p.len() == 1 {
        return p[0];
    }
    let (i, f) = polyline_locate(p, t);
    p[i].lerp(p[(i + 1).min(p.len() - 1)], f)
}

fn polyline_tangent(p: &[DVec3], t: f64) -> DVec3 {
    if p.len() < 2 {
        return DVec3::ZERO;
    }
    let (i, _) = polyline_locate(p, t);
    (p[i + 1] - p[i]).normalize_or_zero()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::DVec2;

    #[test]
    fn arc_from_sketch() {
        let c2 = Curve2::Arc { center: DVec2::ZERO, radius: 2.0, start_angle: 0.0, end_angle: 1.5, ccw: true };
        let c3 = Curve3::from_curve2_on_plane(&c2, &Plane::XZ);
        for i in 0..=10 {
            let t = i as f64 / 10.0;
            let p2 = Plane::XZ.to_world(c2.point_at(t));
            assert!(c3.point_at(t).abs_diff_eq(p2, 1e-12));
        }
        assert!((c3.length() - 3.0).abs() < 1e-12);
        let r = c3.reversed();
        assert!(r.start().abs_diff_eq(c3.end(), 1e-12));
        assert!(r.point_at(0.3).abs_diff_eq(c3.point_at(0.7), 1e-12));
    }

    #[test]
    fn closest_param_on_circle() {
        let c = Curve3::circle(DVec3::ZERO, DVec3::Z, 1.0);
        let t = c.closest_param(DVec3::new(0.0, 5.0, 1.0));
        assert!(c.point_at(t).abs_diff_eq(DVec3::Y, 1e-9) || c.point_at(t).abs_diff_eq(-DVec3::Y, 1e-9));
        let tess = c.tessellate(0.001, 0.2);
        assert!(tess.len() > 30);
    }

    #[test]
    fn transformed_arc() {
        let c = Curve3::circle(DVec3::ZERO, DVec3::Z, 1.0);
        let m = DMat4::from_scale(DVec3::splat(2.0)) * DMat4::from_rotation_x(1.0);
        let ct = c.transformed(&m);
        for i in 0..8 {
            let t = i as f64 / 8.0;
            assert!(ct.point_at(t).abs_diff_eq(m.transform_point3(c.point_at(t)), 1e-12));
        }
    }
}
