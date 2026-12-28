//! Point and derivative evaluation.

use super::{frame, Surface};
use cad_core::DVec3;

impl Surface {
    /// Point at (u, v). Faceted surfaces return the origin.
    pub fn eval(&self, u: f64, v: f64) -> DVec3 {
        match self {
            Surface::Plane(p) => p.origin + p.x_dir * u + p.y_dir * v,
            Surface::Cylinder { axis, ref_dir, radius } => {
                let (e1, e2, d) = frame(axis.dir, *ref_dir);
                axis.origin + (e1 * u.cos() + e2 * u.sin()) * *radius + d * v
            }
            Surface::Cone { axis, ref_dir, radius, half_angle } => {
                let (e1, e2, d) = frame(axis.dir, *ref_dir);
                let r = radius + v * half_angle.tan();
                axis.origin + (e1 * u.cos() + e2 * u.sin()) * r + d * v
            }
            Surface::Sphere { center, dir, ref_dir, radius } => {
                let (e1, e2, d) = frame(*dir, *ref_dir);
                *center + ((e1 * u.cos() + e2 * u.sin()) * v.cos() + d * v.sin()) * *radius
            }
            Surface::Torus { center, dir, ref_dir, major, minor } => {
                let (e1, e2, d) = frame(*dir, *ref_dir);
                *center + (e1 * u.cos() + e2 * u.sin()) * (major + minor * v.cos()) + d * (minor * v.sin())
            }
            Surface::Extrusion { curve, dir } => curve.point_at(u) + *dir * v,
            Surface::Revolution { curve, axis } => axis.rotation(u).transform_point3(curve.point_at(v)),
            Surface::Nurbs(n) => n.eval(u, v),
            Surface::Faceted => DVec3::ZERO,
        }
    }

    /// First partial derivatives (dS/du, dS/dv).
    pub fn partials(&self, u: f64, v: f64) -> (DVec3, DVec3) {
        match self {
            Surface::Plane(p) => (p.x_dir, p.y_dir),
            Surface::Cylinder { axis, ref_dir, radius } => {
                let (e1, e2, d) = frame(axis.dir, *ref_dir);
                ((e2 * u.cos() - e1 * u.sin()) * *radius, d)
            }
            Surface::Cone { axis, ref_dir, radius, half_angle } => {
                let (e1, e2, d) = frame(axis.dir, *ref_dir);
                let t = half_angle.tan();
                let r = radius + v * t;
                ((e2 * u.cos() - e1 * u.sin()) * r, (e1 * u.cos() + e2 * u.sin()) * t + d)
            }
            Surface::Sphere { center: _, dir, ref_dir, radius } => {
                let (e1, e2, d) = frame(*dir, *ref_dir);
                let rho = e1 * u.cos() + e2 * u.sin();
                let tan = e2 * u.cos() - e1 * u.sin();
                (tan * (radius * v.cos()), (d * v.cos() - rho * v.sin()) * *radius)
            }
            Surface::Torus { center: _, dir, ref_dir, major, minor } => {
                let (e1, e2, d) = frame(*dir, *ref_dir);
                let rho = e1 * u.cos() + e2 * u.sin();
                let tan = e2 * u.cos() - e1 * u.sin();
                (tan * (major + minor * v.cos()), (d * v.cos() - rho * v.sin()) * *minor)
            }
            Surface::Extrusion { curve, dir } => (curve.derivative_at(u), *dir),
            Surface::Nurbs(n) => {
                let d = n.derivs(u, v, 1);
                (d[1][0], d[0][1])
            }
            Surface::Revolution { curve, axis } => {
                let rot = axis.rotation(u);
                let pt = rot.transform_point3(curve.point_at(v));
                let du = axis.dir.normalize_or_zero().cross(pt - axis.origin);
                let dv = rot.transform_vector3(curve.derivative_at(v));
                (du, dv)
            }
            Surface::Faceted => (DVec3::ZERO, DVec3::ZERO),
        }
    }

    /// Natural unit normal `du x dv` (zero at singular points).
    pub fn normal(&self, u: f64, v: f64) -> DVec3 {
        match self {
            Surface::Plane(p) => p.normal,
            Surface::Sphere { center, .. } => (self.eval(u, v) - *center).normalize_or_zero(),
            Surface::Faceted => DVec3::ZERO,
            _ => {
                let (du, dv) = self.partials(u, v);
                let n = du.cross(dv);
                if n.length_squared() > 1e-24 {
                    n.normalize()
                } else {
                    // Singular point (cone apex, pole): nudge inward into parameter domain.
                    let dv_step = if matches!(self, Surface::Revolution { .. }) && v > 0.5 { -1e-5 } else { 1e-5 };
                    let (du, dv) = self.partials(u, v + dv_step);
                    let n2 = du.cross(dv);
                    if n2.length_squared() > 1e-24 {
                        n2.normalize()
                    } else {
                        let (du, dv) = self.partials(u + 1e-5, v);
                        du.cross(dv).normalize_or_zero()
                    }
                }
            }
        }
    }
}
