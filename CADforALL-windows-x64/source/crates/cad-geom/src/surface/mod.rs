//! Exact surfaces used by B-rep faces.
//!
//! Every surface has a natural parametrisation `(u, v) -> point` and a
//! natural normal `dS/du x dS/dv`. For the analytic quadrics the natural
//! normal points *away* from the axis / centre (outward).

mod eval;
mod offset;
mod project;

use crate::curve3::Curve3;
use crate::nurbs::NurbsSurface;
use cad_core::{any_perpendicular, Axis, DMat4, DVec3, Plane};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Surface {
    /// `origin + u x_dir + v y_dir`.
    Plane(Plane),
    /// `axis.origin + r (cos u e1 + sin u e2) + v axis.dir`, e1 = ref_dir, e2 = dir x e1.
    Cylinder { axis: Axis, ref_dir: DVec3, radius: f64 },
    /// Like a cylinder whose radius at height v is `radius + v tan(half_angle)`.
    Cone { axis: Axis, ref_dir: DVec3, radius: f64, half_angle: f64 },
    /// `center + r (cos v (cos u e1 + sin u e2) + sin v dir)`.
    Sphere { center: DVec3, dir: DVec3, ref_dir: DVec3, radius: f64 },
    /// `center + (major + minor cos v) (cos u e1 + sin u e2) + minor sin v dir`.
    Torus { center: DVec3, dir: DVec3, ref_dir: DVec3, major: f64, minor: f64 },
    /// `curve(u) + v dir` (u normalised curve parameter).
    Extrusion { curve: Curve3, dir: DVec3 },
    /// `rotate(axis, u) * curve(v)`.
    Revolution { curve: Curve3, axis: Axis },
    Nurbs(NurbsSurface),
    /// No exact geometry known (imported / mesh-only faces). The face's
    /// tessellation is its geometry.
    Faceted,
}

impl Surface {
    pub fn cylinder(axis: Axis, radius: f64) -> Surface {
        Surface::Cylinder { axis, ref_dir: any_perpendicular(axis.dir), radius }
    }
    pub fn sphere(center: DVec3, radius: f64) -> Surface {
        Surface::Sphere { center, dir: DVec3::Z, ref_dir: DVec3::X, radius }
    }
    pub fn torus(axis: Axis, major: f64, minor: f64) -> Surface {
        Surface::Torus { center: axis.origin, dir: axis.dir, ref_dir: any_perpendicular(axis.dir), major, minor }
    }

    /// Short name (for UI / debugging).
    pub fn kind_name(&self) -> &'static str {
        match self {
            Surface::Plane(_) => "plane",
            Surface::Cylinder { .. } => "cylinder",
            Surface::Cone { .. } => "cone",
            Surface::Sphere { .. } => "sphere",
            Surface::Torus { .. } => "torus",
            Surface::Extrusion { .. } => "extrusion",
            Surface::Revolution { .. } => "revolution",
            Surface::Nurbs(_) => "nurbs",
            Surface::Faceted => "faceted",
        }
    }

    pub fn is_analytic(&self) -> bool {
        matches!(
            self,
            Surface::Plane(_) | Surface::Cylinder { .. } | Surface::Cone { .. } | Surface::Sphere { .. } | Surface::Torus { .. }
        )
    }

    /// Natural unit normal at the point of the surface closest to `p`.
    pub fn normal_at_point(&self, p: DVec3) -> Option<DVec3> {
        let (u, v) = self.project(p)?;
        let n = self.normal(u, v);
        if n.length_squared() > 0.5 { Some(n) } else { None }
    }

    /// Distance from `p` to the surface (None for faceted surfaces).
    pub fn distance(&self, p: DVec3) -> Option<f64> {
        let (u, v) = self.project(p)?;
        Some((self.eval(u, v) - p).length())
    }

    /// Apply a similarity transform (rotation / translation / uniform scale /
    /// reflection). The natural normal of non-analytic surfaces may flip under
    /// reflections; callers re-derive face orientation.
    pub fn transformed(&self, m: &DMat4) -> Surface {
        let tp = |p: DVec3| m.transform_point3(p);
        let tv = |v: DVec3| m.transform_vector3(v);
        let tax = |a: &Axis| Axis::new(tp(a.origin), tv(a.dir));
        match self {
            Surface::Plane(p) => Surface::Plane(p.transformed(m)),
            Surface::Cylinder { axis, ref_dir, radius } => {
                let (e1, _, _) = frame(axis.dir, *ref_dir);
                let sr = tv(e1).length();
                Surface::Cylinder { axis: tax(axis), ref_dir: tv(e1).normalize_or(e1), radius: radius * sr }
            }
            Surface::Cone { axis, ref_dir, radius, half_angle } => {
                let (e1, _, d) = frame(axis.dir, *ref_dir);
                let sr = tv(e1).length();
                let sa = tv(d).length().max(1e-300);
                Surface::Cone {
                    axis: tax(axis),
                    ref_dir: tv(e1).normalize_or(e1),
                    radius: radius * sr,
                    half_angle: (half_angle.tan() * (sr / sa)).atan(),
                }
            }
            Surface::Sphere { center, dir, ref_dir, radius } => {
                let (e1, _, d) = frame(*dir, *ref_dir);
                let sr = tv(e1).length();
                Surface::Sphere {
                    center: tp(*center),
                    dir: tv(d).normalize_or(d),
                    ref_dir: tv(e1).normalize_or(e1),
                    radius: radius * sr,
                }
            }
            Surface::Torus { center, dir, ref_dir, major, minor } => {
                let (e1, _, d) = frame(*dir, *ref_dir);
                let sr = tv(e1).length();
                let sz = tv(d).length();
                Surface::Torus {
                    center: tp(*center),
                    dir: tv(d).normalize_or(d),
                    ref_dir: tv(e1).normalize_or(e1),
                    major: major * sr,
                    minor: minor * (0.5 * (sr + sz)),
                }
            }
            Surface::Extrusion { curve, dir } => Surface::Extrusion { curve: curve.transformed(m), dir: tv(*dir) },
            Surface::Revolution { curve, axis } => Surface::Revolution { curve: curve.transformed(m), axis: tax(axis) },
            Surface::Nurbs(n) => Surface::Nurbs(n.transformed(m)),
            Surface::Faceted => Surface::Faceted,
        }
    }

    /// True if both describe the same point set (analytic surfaces only),
    /// within `tol`.
    pub fn same_geometry(&self, other: &Surface, tol: f64) -> bool {
        match (self, other) {
            (Surface::Plane(a), Surface::Plane(b)) => {
                a.normal.normalize_or_zero().cross(b.normal.normalize_or_zero()).length() < 1e-7
                    && b.signed_distance(a.origin).abs() < tol
            }
            (Surface::Cylinder { axis: a, radius: ra, .. }, Surface::Cylinder { axis: b, radius: rb, .. }) => {
                (ra.abs() - rb.abs()).abs() < tol
                    && a.dir.normalize_or_zero().cross(b.dir.normalize_or_zero()).length() < 1e-7
                    && b.distance(a.origin) < tol
            }
            (Surface::Sphere { center: a, radius: ra, .. }, Surface::Sphere { center: b, radius: rb, .. }) => {
                (ra.abs() - rb.abs()).abs() < tol && (*a - *b).length() < tol
            }
            (
                Surface::Cone { axis: a, radius: ra, half_angle: ha, .. },
                Surface::Cone { axis: b, radius: rb, half_angle: hb, .. },
            ) => {
                let da = a.dir.normalize_or_zero();
                let db = b.dir.normalize_or_zero();
                if da.cross(db).length() >= 1e-7 || b.distance(a.origin) >= tol {
                    return false;
                }
                let sign = if da.dot(db) >= 0.0 { 1.0 } else { -1.0 };
                if (ha.abs() - hb.abs()).abs() >= 1e-7 {
                    return false;
                }
                // Radius of cone `b` evaluated at `a.origin` along `b`'s axis:
                let v = (a.origin - b.origin).dot(db);
                let rb_at_a = rb + v * hb.tan();
                (ra - rb_at_a).abs() < tol && (ha.tan() - sign * hb.tan()).abs() < 1e-7
            }
            (
                Surface::Torus { center: ca, dir: da, major: ma, minor: na, .. },
                Surface::Torus { center: cb, dir: db, major: mb, minor: nb, .. },
            ) => {
                (*ca - *cb).length() < tol
                    && da.normalize_or_zero().cross(db.normalize_or_zero()).length() < 1e-7
                    && (ma - mb).abs() < tol
                    && (na.abs() - nb.abs()).abs() < tol
            }
            _ => false,
        }
    }
}

/// Orthonormal frame (e1, e2, d) for axis-based surfaces.
pub(crate) fn frame(dir: DVec3, ref_dir: DVec3) -> (DVec3, DVec3, DVec3) {
    let d = dir.normalize();
    let mut e1 = ref_dir - d * ref_dir.dot(d);
    if e1.length_squared() < 1e-18 {
        e1 = any_perpendicular(d);
    }
    let e1 = e1.normalize();
    (e1, d.cross(e1), d)
}

#[cfg(test)]
mod tests;
