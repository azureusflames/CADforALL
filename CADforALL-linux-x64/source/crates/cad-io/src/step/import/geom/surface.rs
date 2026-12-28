//! Surfaces with evaluation, inverse parametrisation and metric helpers.

use super::curve::{minimize_1d, Curve3};
use super::frame::Frame;
use super::nurbs::NurbsSurface;
use cad_core::DVec3;
use std::f64::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Debug)]
pub enum Surface {
    Plane(Frame),
    Cylinder(Frame, f64),
    /// frame, radius at v = 0, tan(semi angle)
    Cone(Frame, f64, f64),
    Sphere(Frame, f64),
    /// frame, major radius, minor radius
    Torus(Frame, f64, f64),
    BSpline { s: Box<NurbsSurface>, closed_u: bool, closed_v: bool, grid: Vec<(f64, f64, DVec3)> },
    /// u = rotation angle about `axis.z` through `axis.o`, v = curve parameter.
    Revolution { curve: Box<Curve3>, axis: Frame },
    /// u = curve parameter, v = distance along unit `dir`.
    Extrusion { curve: Box<Curve3>, dir: DVec3 },
}

fn wrap(t: f64, lo: f64, p: f64) -> f64 {
    lo + (t - lo).rem_euclid(p)
}

impl Surface {
    pub fn bspline(s: NurbsSurface, closed_u: bool, closed_v: bool) -> Surface {
        let ((u0, u1), (v0, v1)) = (s.range_u(), s.range_v());
        let n = 24;
        let mut grid = Vec::with_capacity((n + 1) * (n + 1));
        for i in 0..=n {
            for j in 0..=n {
                let (u, v) = (u0 + (u1 - u0) * i as f64 / n as f64, v0 + (v1 - v0) * j as f64 / n as f64);
                grid.push((u, v, s.eval(u, v)));
            }
        }
        Surface::BSpline { s: Box::new(s), closed_u, closed_v, grid }
    }

    pub fn eval(&self, u: f64, v: f64) -> DVec3 {
        let radial = |f: &Frame, u: f64| f.x * u.cos() + f.y * u.sin();
        match self {
            Surface::Plane(f) => f.o + f.x * u + f.y * v,
            Surface::Cylinder(f, r) => f.o + radial(f, u) * *r + f.z * v,
            Surface::Cone(f, r, t) => f.o + radial(f, u) * (r + v * t) + f.z * v,
            Surface::Sphere(f, r) => f.o + radial(f, u) * (r * v.cos()) + f.z * (r * v.sin()),
            Surface::Torus(f, big, r) => f.o + radial(f, u) * (big + r * v.cos()) + f.z * (r * v.sin()),
            Surface::BSpline { s, closed_u, closed_v, .. } => {
                let ((u0, u1), (v0, v1)) = (s.range_u(), s.range_v());
                let u = if *closed_u { wrap(u, u0, u1 - u0) } else { u };
                let v = if *closed_v { wrap(v, v0, v1 - v0) } else { v };
                s.eval(u, v)
            }
            Surface::Revolution { curve, axis } => {
                let p = curve.eval(v) - axis.o;
                let zc = p.dot(axis.z);
                let rv = p - axis.z * zc;
                axis.o + axis.z * zc + rv * u.cos() + axis.z.cross(rv) * u.sin()
            }
            Surface::Extrusion { curve, dir } => curve.eval(u) + *dir * v,
        }
    }

    pub fn periods(&self) -> (Option<f64>, Option<f64>) {
        match self {
            Surface::Plane(_) => (None, None),
            Surface::Extrusion { curve, .. } => (curve.period(), None),
            Surface::Cylinder(..) | Surface::Cone(..) | Surface::Sphere(..) => (Some(TAU), None),
            Surface::Torus(..) => (Some(TAU), Some(TAU)),
            Surface::Revolution { curve, .. } => (Some(TAU), curve.period()),
            Surface::BSpline { s, closed_u, closed_v, .. } => {
                let ((u0, u1), (v0, v1)) = (s.range_u(), s.range_v());
                (closed_u.then_some(u1 - u0), closed_v.then_some(v1 - v0))
            }
        }
    }

    /// Natural (lo, hi) limits of a parameter (`axis` 0 = u, 1 = v), used to
    /// close a face bounded by a single loop winding around the other axis.
    pub fn natural_limits(&self, axis: usize) -> (Option<f64>, Option<f64>) {
        match (self, axis) {
            (Surface::Sphere(..), 1) => (Some(-FRAC_PI_2), Some(FRAC_PI_2)),
            (Surface::Cone(_, r, t), 1) if t.abs() > 1e-12 => {
                let apex = -r / t;
                if apex < 0.0 { (Some(apex), None) } else { (None, Some(apex)) }
            }
            (Surface::BSpline { s, .. }, 0) => (Some(s.range_u().0), Some(s.range_u().1)),
            (Surface::BSpline { s, .. }, 1) => (Some(s.range_v().0), Some(s.range_v().1)),
            (Surface::Revolution { curve, .. }, 1) if curve.period().is_none() && !matches!(**curve, Curve3::Line { .. }) => {
                let (a, b) = curve.search_range(DVec3::ZERO);
                (Some(a), Some(b))
            }
            _ => (None, None),
        }
    }

    /// Parameters of the point closest to `p` (`hint`: nearby parameters).
    pub fn inverse(&self, p: DVec3, hint: Option<(f64, f64)>) -> (f64, f64) {
        let ang = |l: DVec3| l.y.atan2(l.x);
        match self {
            Surface::Plane(f) => {
                let l = f.to_local(p);
                (l.x, l.y)
            }
            Surface::Cylinder(f, _) => {
                let l = f.to_local(p);
                (ang(l), l.z)
            }
            Surface::Cone(f, r, t) => {
                let l = f.to_local(p);
                let rho = l.x.hypot(l.y);
                (ang(l), (l.z + (rho - r) * t) / (1.0 + t * t))
            }
            Surface::Sphere(f, _) => {
                let l = f.to_local(p);
                (ang(l), l.z.atan2(l.x.hypot(l.y)))
            }
            Surface::Torus(f, big, _) => {
                let l = f.to_local(p);
                (ang(l), l.z.atan2(l.x.hypot(l.y) - big))
            }
            Surface::BSpline { grid, .. } => self.inverse_numeric(p, hint, grid),
            Surface::Revolution { curve, axis } => {
                let l = p - axis.o;
                let (zp, rp) = (l.dot(axis.z), l - axis.z * l.dot(axis.z));
                let rho = rp.length();
                let (a, b) = curve.search_range(axis.o);
                let u_of = |v: f64| -> f64 {
                    if rho < 1e-10 {
                        return hint.map_or(0.0, |h| h.0);
                    }
                    let c = curve.eval(v) - axis.o;
                    let rc = c - axis.z * c.dot(axis.z);
                    if rc.length_squared() < 1e-20 {
                        return hint.map_or(0.0, |h| h.0);
                    }
                    rc.cross(rp).dot(axis.z).atan2(rc.dot(rp))
                };
                let d_pos = |t: f64| {
                    let c = curve.eval(t) - axis.o;
                    let zc = c.dot(axis.z);
                    (zc - zp).powi(2) + ((c - axis.z * zc).length() - rho).powi(2)
                };
                let v0 = minimize_1d(&d_pos, a, b, 128);
                let u0 = u_of(v0);
                let mut cands = vec![(u0, v0), (wrap(u0 + std::f64::consts::PI, -std::f64::consts::PI, TAU), v0)];
                if let Some(h) = hint {
                    cands.push(h);
                }
                let mut best = (u0, v0, f64::INFINITY);
                for (cu, cv) in cands {
                    let (ru, rv) = self.gauss_newton(p, cu, cv);
                    let err = (self.eval(ru, rv) - p).length_squared();
                    if err < best.2 {
                        best = (ru, rv, err);
                    }
                }
                (wrap(best.0, -std::f64::consts::PI, TAU), best.1)
            }
            Surface::Extrusion { curve, dir } => {
                let proj = |q: DVec3| q - *dir * q.dot(*dir);
                let pp = proj(p);
                let u = match **curve {
                    Curve3::Line { o, d } => {
                        let pd = proj(d);
                        if pd.length_squared() > 1e-24 { (pp - proj(o)).dot(pd) / pd.length_squared() } else { 0.0 }
                    }
                    _ => {
                        let (a, b) = curve.search_range(p);
                        minimize_1d(&|t: f64| (proj(curve.eval(t)) - pp).length_squared(), a, b, 128)
                    }
                };
                (u, (p - curve.eval(u)).dot(*dir))
            }
        }
    }

    fn inverse_numeric(&self, p: DVec3, hint: Option<(f64, f64)>, grid: &[(f64, f64, DVec3)]) -> (f64, f64) {
        let mut starts = Vec::new();
        if let Some(h) = hint {
            starts.push(h);
        }
        if let Some(g) = grid.iter().min_by(|a, b| (a.2 - p).length_squared().total_cmp(&(b.2 - p).length_squared())) {
            starts.push((g.0, g.1));
        }
        let mut best = (0.0, 0.0, f64::INFINITY);
        for (u, v) in starts {
            let (u, v) = self.gauss_newton(p, u, v);
            let d = (self.eval(u, v) - p).length_squared();
            if d < best.2 {
                best = (u, v, d);
            }
        }
        (best.0, best.1)
    }

    fn gauss_newton(&self, p: DVec3, mut u: f64, mut v: f64) -> (f64, f64) {
        let (lu, lv) = (self.natural_limits(0), self.natural_limits(1));
        let (pu, pv) = self.periods();
        for _ in 0..30 {
            let s = self.eval(u, v);
            let r = p - s;
            let (su, sv) = self.derivs(u, v);
            let (a, b, c) = (su.dot(su), su.dot(sv), sv.dot(sv));
            let det = a * c - b * b;
            if det.abs() < 1e-30 {
                break;
            }
            let (ru, rv) = (su.dot(r), sv.dot(r));
            let du = (c * ru - b * rv) / det;
            let dv = (a * rv - b * ru) / det;
            u += du;
            v += dv;
            if pu.is_none() {
                u = u.clamp(lu.0.unwrap_or(f64::MIN), lu.1.unwrap_or(f64::MAX));
            }
            if pv.is_none() {
                v = v.clamp(lv.0.unwrap_or(f64::MIN), lv.1.unwrap_or(f64::MAX));
            }
            if du.abs() + dv.abs() < 1e-12 {
                break;
            }
        }
        (u, v)
    }

    /// Partial derivatives by central differences.
    pub fn derivs(&self, u: f64, v: f64) -> (DVec3, DVec3) {
        let h = 1e-6;
        let su = (self.eval(u + h, v) - self.eval(u - h, v)) / (2.0 * h);
        let sv = (self.eval(u, v + h) - self.eval(u, v - h)) / (2.0 * h);
        (su, sv)
    }

    /// Unit normal `Su × Sv` (nudged off singular points).
    pub fn normal(&self, u: f64, v: f64) -> DVec3 {
        for k in 0..4 {
            let e = 1e-4 * k as f64;
            let (su, sv) = self.derivs(u + e, v + e);
            let n = su.cross(sv);
            if n.length_squared() > 1e-24 {
                return n.normalize();
            }
        }
        DVec3::ZERO
    }

    pub fn is_plane(&self) -> bool {
        matches!(self, Surface::Plane(_))
    }
}
