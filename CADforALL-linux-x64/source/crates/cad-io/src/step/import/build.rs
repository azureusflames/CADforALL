//! STEP geometry entities → evaluable curves and surfaces.

use super::geom::nurbs::{expand_knots, generated_knots, NurbsCurve, NurbsSurface};
use super::geom::{Curve3, Frame, Surface};
use super::units::Units;
use crate::step::parser::{Entity, StepFile, Value};
use cad_core::{DVec3, DVec4};

pub struct Builder<'a> {
    pub f: &'a StepFile,
    pub u: Units,
}

fn nums(v: Option<&Value>) -> Vec<f64> {
    v.and_then(|v| v.as_list()).map(|l| l.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default()
}
fn ints(v: Option<&Value>) -> Vec<i64> {
    v.and_then(|v| v.as_list()).map(|l| l.iter().filter_map(|x| x.as_int()).collect()).unwrap_or_default()
}

impl<'a> Builder<'a> {
    pub fn with_units(&self, u: Units) -> Builder<'a> {
        Builder { f: self.f, u }
    }

    pub fn get(&self, v: Option<&Value>) -> Option<&'a Entity> {
        self.f.deref(v?)
    }

    pub fn point(&self, v: Option<&Value>) -> Option<DVec3> {
        let e = self.get(v)?;
        match e.kind() {
            "CARTESIAN_POINT" => {
                let c = nums(e.arg(1));
                let p = DVec3::new(*c.first()?, c.get(1).copied().unwrap_or(0.0), c.get(2).copied().unwrap_or(0.0));
                (p * self.u.len).is_finite().then_some(p * self.u.len)
            }
            "VERTEX_POINT" => self.point(e.arg(1)),
            _ => None,
        }
    }

    pub fn direction(&self, v: Option<&Value>) -> Option<DVec3> {
        let e = self.get(v)?;
        let c = nums(e.arg(1));
        let d = DVec3::new(*c.first()?, c.get(1).copied().unwrap_or(0.0), c.get(2).copied().unwrap_or(0.0));
        (d.is_finite() && d.length_squared() > 1e-30).then(|| d.normalize())
    }

    /// VECTOR → (unit direction, magnitude in mm).
    pub fn vector(&self, v: Option<&Value>) -> Option<(DVec3, f64)> {
        let e = self.get(v)?;
        match e.kind() {
            "VECTOR" => Some((self.direction(e.arg(1))?, e.arg(2)?.as_f64()? * self.u.len)),
            "DIRECTION" => Some((self.direction(v)?, 1.0)),
            _ => None,
        }
    }

    pub fn placement(&self, v: Option<&Value>) -> Option<Frame> {
        let e = self.get(v)?;
        match e.kind() {
            "AXIS2_PLACEMENT_3D" => Some(Frame::new(self.point(e.arg(1))?, self.direction(e.arg(2)), self.direction(e.arg(3)))),
            "AXIS1_PLACEMENT" => Some(Frame::new(self.point(e.arg(1))?, self.direction(e.arg(2)), None)),
            _ => None,
        }
    }

    fn control_points(&self, v: Option<&Value>) -> Option<Vec<DVec3>> {
        v?.as_list()?.iter().map(|p| self.point(Some(p))).collect()
    }

    pub fn curve(&self, v: Option<&Value>) -> Option<Curve3> {
        self.curve_depth(v, 0)
    }

    fn curve_depth(&self, v: Option<&Value>, depth: usize) -> Option<Curve3> {
        if depth > 8 {
            return None;
        }
        let e = self.get(v)?;
        if e.has("B_SPLINE_CURVE") || e.kind().contains("B_SPLINE_CURVE") || e.kind() == "BEZIER_CURVE" || e.kind().ends_with("UNIFORM_CURVE") {
            return self.bspline_curve(e);
        }
        match e.kind() {
            "LINE" => {
                let (d, _) = self.vector(e.arg(2))?;
                Some(Curve3::Line { o: self.point(e.arg(1))?, d })
            }
            "CIRCLE" => Some(Curve3::Circle { f: self.placement(e.arg(1))?, r: e.arg(2)?.as_f64()? * self.u.len }),
            "ELLIPSE" => Some(Curve3::Ellipse {
                f: self.placement(e.arg(1))?,
                a: e.arg(2)?.as_f64()? * self.u.len,
                b: e.arg(3)?.as_f64()? * self.u.len,
            }),
            "POLYLINE" => Some(Curve3::Polyline(self.control_points(e.arg(1))?)),
            "SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE" | "TRIMMED_CURVE" | "BOUNDED_CURVE" => {
                self.curve_depth(e.arg(1), depth + 1)
            }
            _ => None,
        }
    }

    fn bspline_curve(&self, e: &Entity) -> Option<Curve3> {
        // Simple instances carry a name first; complex ones do not.
        let (base, off): (&[Value], usize) = match e.part("B_SPLINE_CURVE") {
            Some(a) if e.is_complex() => (a, 0),
            _ => (e.args(), 1),
        };
        let degree = usize::try_from(base.get(off)?.as_int()?).ok().filter(|&d| (1..=64).contains(&d))?;
        let pts = self.control_points(base.get(off + 1))?;
        if pts.len() <= degree || pts.len() > 100_000 {
            return None;
        }
        let closed_flag = base.get(off + 3).and_then(|v| v.as_bool()).unwrap_or(false);
        let kind = e.parts.iter().map(|p| p.0.as_str()).find(|k| k.contains("UNIFORM") || k.starts_with("BEZIER")).unwrap_or("");
        let knots = if let Some(k) = e.part("B_SPLINE_CURVE_WITH_KNOTS").filter(|_| e.is_complex()) {
            expand_knots(&ints(k.first()), &nums(k.get(1)), pts.len(), degree)?
        } else if e.kind() == "B_SPLINE_CURVE_WITH_KNOTS" {
            expand_knots(&ints(e.arg(6)), &nums(e.arg(7)), pts.len(), degree)?
        } else {
            generated_knots(if kind.starts_with("UNIFORM") { "UNIFORM" } else { "CLAMPED" }, pts.len(), degree)
        };
        let w = e.part("RATIONAL_B_SPLINE_CURVE").map(|a| nums(a.first())).unwrap_or_default();
        let cp: Vec<DVec4> = pts.iter().enumerate().map(|(i, p)| p.extend(if w.len() == pts.len() { w[i] } else { 1.0 })).collect();
        let c = NurbsCurve::new(degree, cp, knots)?;
        let (a, b) = c.range();
        let closed = closed_flag || (c.eval(a) - c.eval(b)).length() < 1e-9 * (1.0 + c.eval(a).length());
        Some(Curve3::BSpline { c, closed })
    }

    pub fn surface(&self, v: Option<&Value>) -> Option<Surface> {
        self.surface_depth(v, 0)
    }

    fn surface_depth(&self, v: Option<&Value>, depth: usize) -> Option<Surface> {
        if depth > 8 {
            return None;
        }
        let e = self.get(v)?;
        if e.has("B_SPLINE_SURFACE") || e.kind().contains("B_SPLINE_SURFACE") || e.kind() == "BEZIER_SURFACE" || e.kind().ends_with("UNIFORM_SURFACE") {
            return self.bspline_surface(e);
        }
        let len = |i: usize| e.arg(i).and_then(|x| x.as_f64()).map(|x| x * self.u.len);
        match e.kind() {
            "PLANE" => Some(Surface::Plane(self.placement(e.arg(1))?)),
            "CYLINDRICAL_SURFACE" => Some(Surface::Cylinder(self.placement(e.arg(1))?, len(2)?)),
            "CONICAL_SURFACE" => {
                let a = e.arg(3)?.as_f64()? * self.u.ang;
                Some(Surface::Cone(self.placement(e.arg(1))?, len(2)?, a.tan()))
            }
            "SPHERICAL_SURFACE" => Some(Surface::Sphere(self.placement(e.arg(1))?, len(2)?)),
            "TOROIDAL_SURFACE" | "DEGENERATE_TOROIDAL_SURFACE" => Some(Surface::Torus(self.placement(e.arg(1))?, len(2)?, len(3)?)),
            "SURFACE_OF_REVOLUTION" => {
                Some(Surface::Revolution { curve: Box::new(self.curve(e.arg(1))?), axis: self.placement(e.arg(2))? })
            }
            "SURFACE_OF_LINEAR_EXTRUSION" => {
                Some(Surface::Extrusion { curve: Box::new(self.curve(e.arg(1))?), dir: self.vector(e.arg(2))?.0 })
            }
            "RECTANGULAR_TRIMMED_SURFACE" | "CURVE_BOUNDED_SURFACE" => self.surface_depth(e.arg(1), depth + 1),
            _ => None,
        }
    }

    fn bspline_surface(&self, e: &Entity) -> Option<Surface> {
        let (base, off): (&[Value], usize) = match e.part("B_SPLINE_SURFACE") {
            Some(a) if e.is_complex() => (a, 0),
            _ => (e.args(), 1),
        };
        let du = usize::try_from(base.get(off)?.as_int()?).ok().filter(|&d| (1..=64).contains(&d))?;
        let dv = usize::try_from(base.get(off + 1)?.as_int()?).ok().filter(|&d| (1..=64).contains(&d))?;
        let rows: Vec<Vec<DVec3>> = base.get(off + 2)?.as_list()?.iter().map(|r| self.control_points(Some(r))).collect::<Option<_>>()?;
        let (nu, nv) = (rows.len(), rows.first()?.len());
        if nu <= du || nv <= dv || nu.saturating_mul(nv) > 100_000 {
            return None;
        }
        let kind = e.parts.iter().map(|p| p.0.as_str()).find(|k| k.contains("UNIFORM") || k.starts_with("BEZIER")).unwrap_or("");
        let gen_kind = if kind.starts_with("UNIFORM") { "UNIFORM" } else { "CLAMPED" };
        let (ku, kv) = if let Some(k) = e.part("B_SPLINE_SURFACE_WITH_KNOTS").filter(|_| e.is_complex()) {
            (expand_knots(&ints(k.first()), &nums(k.get(2)), nu, du)?, expand_knots(&ints(k.get(1)), &nums(k.get(3)), nv, dv)?)
        } else if e.kind() == "B_SPLINE_SURFACE_WITH_KNOTS" {
            (expand_knots(&ints(e.arg(8)), &nums(e.arg(10)), nu, du)?, expand_knots(&ints(e.arg(9)), &nums(e.arg(11)), nv, dv)?)
        } else {
            (generated_knots(gen_kind, nu, du), generated_knots(gen_kind, nv, dv))
        };
        let w: Vec<Vec<f64>> = e
            .part("RATIONAL_B_SPLINE_SURFACE")
            .and_then(|a| a.first()?.as_list().map(|l| l.iter().map(|r| nums(Some(r))).collect()))
            .unwrap_or_default();
        let cp: Vec<Vec<DVec4>> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| r.iter().enumerate().map(|(j, p)| p.extend(w.get(i).and_then(|row| row.get(j)).copied().unwrap_or(1.0))).collect())
            .collect();
        let s = NurbsSurface::new(du, dv, cp, ku, kv)?;
        let tol = 1e-7 * (1.0 + rows[0][0].length());
        let ((u0, u1), (v0, v1)) = (s.range_u(), s.range_v());
        let same = |a: DVec3, b: DVec3| (a - b).length() < tol;
        let geo_u = (0..=4).all(|k| { let v = v0 + (v1 - v0) * k as f64 / 4.0; same(s.eval(u0, v), s.eval(u1, v)) });
        let geo_v = (0..=4).all(|k| { let u = u0 + (u1 - u0) * k as f64 / 4.0; same(s.eval(u, v0), s.eval(u, v1)) });
        // Closure is decided geometrically (the U/V_CLOSED flags are often unreliable).
        Some(Surface::bspline(s, geo_u, geo_v))
    }
}
