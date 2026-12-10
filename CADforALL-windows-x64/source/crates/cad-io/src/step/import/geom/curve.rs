//! 3D curves: analytic, B-spline and polyline.

use super::frame::Frame;
use super::nurbs::NurbsCurve;
use cad_core::DVec3;
use std::f64::consts::TAU;

#[derive(Clone, Debug, PartialEq)]
pub enum Curve3 {
    /// `o + d * t` with unit `d` (t in mm).
    Line { o: DVec3, d: DVec3 },
    Circle { f: Frame, r: f64 },
    Ellipse { f: Frame, a: f64, b: f64 },
    BSpline { c: NurbsCurve, closed: bool },
    /// Parameter `t ∈ [0, n-1]`, integer values at the vertices.
    Polyline(Vec<DVec3>),
}

/// Minimise `f` on `[a, b]` by sampling then golden-section refinement.
pub fn minimize_1d(f: &dyn Fn(f64) -> f64, a: f64, b: f64, samples: usize) -> f64 {
    let n = samples.max(2);
    let mut best = (a, f64::INFINITY);
    for i in 0..=n {
        let t = a + (b - a) * i as f64 / n as f64;
        let v = f(t);
        if v < best.1 {
            best = (t, v);
        }
    }
    let h = (b - a) / n as f64;
    let (mut lo, mut hi) = ((best.0 - h).max(a), (best.0 + h).min(b));
    let g = 0.618_033_988_749_895;
    let (mut x1, mut x2) = (hi - g * (hi - lo), lo + g * (hi - lo));
    let (mut f1, mut f2) = (f(x1), f(x2));
    for _ in 0..60 {
        if f1 < f2 {
            hi = x2;
            x2 = x1;
            f2 = f1;
            x1 = hi - g * (hi - lo);
            f1 = f(x1);
        } else {
            lo = x1;
            x1 = x2;
            f1 = f2;
            x2 = lo + g * (hi - lo);
            f2 = f(x2);
        }
    }
    let t = 0.5 * (lo + hi);
    if f(t) <= best.1 { t } else { best.0 }
}

impl Curve3 {
    pub fn eval(&self, t: f64) -> DVec3 {
        match self {
            Curve3::Line { o, d } => *o + *d * t,
            Curve3::Circle { f, r } => f.o + (f.x * t.cos() + f.y * t.sin()) * *r,
            Curve3::Ellipse { f, a, b } => f.o + f.x * (a * t.cos()) + f.y * (b * t.sin()),
            Curve3::BSpline { c, closed } => {
                let (a, b) = c.range();
                let t = if *closed && b > a { a + (t - a).rem_euclid(b - a) } else { t };
                c.eval(t)
            }
            Curve3::Polyline(p) => {
                if p.is_empty() {
                    return DVec3::ZERO;
                }
                let t = t.clamp(0.0, (p.len() - 1) as f64);
                let i = (t.floor() as usize).min(p.len().saturating_sub(2));
                if p.len() == 1 {
                    return p[0];
                }
                p[i].lerp(p[i + 1], t - i as f64)
            }
        }
    }

    /// Period of a closed curve.
    pub fn period(&self) -> Option<f64> {
        match self {
            Curve3::Circle { .. } | Curve3::Ellipse { .. } => Some(TAU),
            Curve3::BSpline { c, closed: true } => Some(c.range().1 - c.range().0),
            _ => None,
        }
    }

    pub fn is_line(&self) -> bool {
        matches!(self, Curve3::Line { .. }) || matches!(self, Curve3::Polyline(p) if p.len() == 2)
    }

    /// A finite parameter interval worth searching for points near `p`.
    pub fn search_range(&self, p: DVec3) -> (f64, f64) {
        match self {
            Curve3::Line { o, d } => {
                let c = (p - *o).dot(*d);
                let h = (p - *o).length() + 1.0;
                (c - h, c + h)
            }
            Curve3::Circle { .. } | Curve3::Ellipse { .. } => (0.0, TAU),
            Curve3::BSpline { c, .. } => c.range(),
            Curve3::Polyline(v) => (0.0, v.len().saturating_sub(1) as f64),
        }
    }

    /// Parameter of the closest point to `p`.
    pub fn closest(&self, p: DVec3) -> f64 {
        match self {
            Curve3::Line { o, d } => (p - *o).dot(*d),
            Curve3::Circle { f, .. } => {
                let l = f.to_local(p);
                l.y.atan2(l.x).rem_euclid(TAU)
            }
            Curve3::Ellipse { f, a, b } => {
                let l = f.to_local(p);
                let t0 = (l.y / b).atan2(l.x / a);
                let d = |t: f64| (self.eval(t) - p).length_squared();
                minimize_1d(&d, t0 - 0.5, t0 + 0.5, 16).rem_euclid(TAU)
            }
            Curve3::Polyline(v) => {
                let mut best = (0.0, f64::INFINITY);
                for i in 0..v.len().saturating_sub(1) {
                    let (a, b) = (v[i], v[i + 1]);
                    let ab = b - a;
                    let s = if ab.length_squared() > 0.0 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
                    let dd = (a + ab * s - p).length_squared();
                    if dd < best.1 {
                        best = (i as f64 + s, dd);
                    }
                }
                best.0
            }
            Curve3::BSpline { c, .. } => {
                let (a, b) = c.range();
                let d = |t: f64| (c.eval(t) - p).length_squared();
                minimize_1d(&d, a, b, (c.cp.len() * 8).clamp(32, 2000))
            }
        }
    }
}
