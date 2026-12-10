//! Per-face surface checks for the exact writer: is the surface type
//! writable, and do the face's loops form a configuration that STEP
//! readers map to parameter space reliably (patch, band, cap)? Spheres get
//! their axis re-chosen so that poles stay out of the face where possible.

use super::Geo;
use cad_core::{any_perpendicular, DVec3};
use cad_geom::{Curve3, Surface};
use std::f64::consts::TAU;

/// Faces without any boundary loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    No,
    /// Full sphere: written with a meridian seam (pole to pole) used twice.
    Sphere,
    /// Full torus: written with a u-seam and a v-seam circle meeting in one vertex.
    Torus,
}

/// The surface (possibly with a re-chosen frame) a face is written on.
#[derive(Clone, Debug)]
pub struct Setup {
    pub surface: Surface,
    pub closed: Closed,
}

/// Decide how face `fi` is written exactly, or why it cannot be.
pub fn setup_face(g: &Geo, fi: usize) -> Result<Setup, String> {
    let f = &g.s.faces[fi];
    let surf = &f.surface;
    match surf {
        Surface::Faceted => return Err("no exact surface (faceted)".into()),
        Surface::Extrusion { curve, .. } | Surface::Revolution { curve, .. } if !curve_writable(curve) => {
            return Err("profile curve type not writable".into());
        }
        _ => {}
    }
    if f.loops.is_empty() {
        return match surf {
            Surface::Sphere { .. } => Ok(Setup { surface: surf.clone(), closed: Closed::Sphere }),
            Surface::Torus { major, minor, .. } if major > minor => Ok(Setup { surface: surf.clone(), closed: Closed::Torus }),
            _ => Err(format!("closed {} face without boundary", surf.kind_name())),
        };
    }
    let loops = loop_points(g, fi);
    if let Surface::Sphere { center, radius, .. } = surf {
        for dir in sphere_axes(g, fi, *center, &loops) {
            let cand = Surface::Sphere { center: *center, dir, ref_dir: any_perpendicular(dir), radius: *radius };
            if config_ok(g, fi, &cand, &loops).is_ok() {
                return Ok(Setup { surface: cand, closed: Closed::No });
            }
        }
        return Err("no sphere axis keeps the poles out of the face".into());
    }
    config_ok(g, fi, surf, &loops)?;
    Ok(Setup { surface: surf.clone(), closed: Closed::No })
}

fn curve_writable(c: &Curve3) -> bool {
    match c {
        Curve3::Polyline(p) => p.len() >= 2,
        _ => true,
    }
}

/// Points of every boundary loop in loop order.
pub fn loop_points(g: &Geo, fi: usize) -> Vec<Vec<DVec3>> {
    let s = g.s;
    s.faces[fi]
        .loops
        .iter()
        .map(|l| {
            let mut pts: Vec<DVec3> = Vec::new();
            for oe in l {
                let e = &s.edges[oe.edge];
                let it: Box<dyn Iterator<Item = &DVec3>> = if oe.forward { Box::new(e.points.iter()) } else { Box::new(e.points.iter().rev()) };
                for p in it {
                    if pts.last().is_none_or(|q| (*q - *p).length() > 0.0) {
                        pts.push(*p);
                    }
                }
            }
            pts
        })
        .collect()
}

/// Candidate sphere axes: the original, loop normals, axes perpendicular
/// to the face centroid direction, the coordinate axes.
fn sphere_axes(g: &Geo, fi: usize, center: DVec3, loops: &[Vec<DVec3>]) -> Vec<DVec3> {
    let mut out = Vec::new();
    if let Surface::Sphere { dir, .. } = &g.s.faces[fi].surface {
        out.push(dir.normalize());
    }
    for l in loops {
        let mut n = DVec3::ZERO;
        for i in 0..l.len() {
            n += (l[i] - center).cross(l[(i + 1) % l.len()] - center);
        }
        if let Some(n) = n.try_normalize() {
            out.push(n);
        }
    }
    let c = g.face_centroid(fi) - center;
    if let Some(c) = c.try_normalize() {
        for a in [DVec3::X, DVec3::Y, DVec3::Z] {
            if let Some(p) = c.cross(a).try_normalize() {
                out.push(p);
            }
        }
    }
    out.extend([DVec3::Z, DVec3::X, DVec3::Y]);
    out
}

/// Periods of the (u, v) parameters, if periodic.
fn periods(s: &Surface, g: &Geo) -> (Option<f64>, Option<f64>) {
    match s {
        Surface::Cylinder { .. } | Surface::Cone { .. } | Surface::Sphere { .. } | Surface::Revolution { .. } => (Some(TAU), None),
        Surface::Torus { .. } => (Some(TAU), Some(TAU)),
        Surface::Extrusion { curve, .. } => ((curve.start() - curve.end()).length() < g.size * 1e-9).then_some(1.0).map_or((None, None), |p| (Some(p), None)),
        Surface::Nurbs(n) => {
            let (u0, u1) = n.domain_u();
            let (v0, v1) = n.domain_v();
            let tol = g.size * 1e-9;
            let closed_u = (0..=4).all(|k| {
                let v = v0 + (v1 - v0) * k as f64 / 4.0;
                (n.eval(u0, v) - n.eval(u1, v)).length() < tol
            });
            let closed_v = (0..=4).all(|k| {
                let u = u0 + (u1 - u0) * k as f64 / 4.0;
                (n.eval(u, v0) - n.eval(u, v1)).length() < tol
            });
            (closed_u.then_some(u1 - u0), closed_v.then_some(v1 - v0))
        }
        _ => (None, None),
    }
}

/// Singular points of the surface (poles, apex).
fn poles(s: &Surface, g: &Geo) -> Vec<DVec3> {
    match s {
        Surface::Sphere { center, dir, radius, .. } => {
            let d = dir.normalize();
            vec![*center + d * *radius, *center - d * *radius]
        }
        Surface::Cone { axis, radius, half_angle, .. } if half_angle.abs() > 1e-12 => {
            vec![axis.origin - axis.dir.normalize() * (*radius / half_angle.tan())]
        }
        Surface::Revolution { curve, axis } => {
            [curve.start(), curve.end()].into_iter().filter(|p| axis.distance(*p) < g.size * 1e-9).collect()
        }
        _ => Vec::new(),
    }
}

/// Number of periods each loop winds around u and v.
fn windings(s: &Surface, loops: &[Vec<DVec3>], per: (Option<f64>, Option<f64>)) -> Vec<(i64, i64)> {
    if per == (None, None) {
        return vec![(0, 0); loops.len()];
    }
    loops
        .iter()
        .map(|l| {
            let uv: Vec<(f64, f64)> = l.iter().filter_map(|p| s.project(*p)).collect();
            let wind = |axis: usize, per: Option<f64>| -> i64 {
                let Some(per) = per else { return 0 };
                let mut total = 0.0;
                for i in 0..uv.len() {
                    let (a, b) = (uv[i], uv[(i + 1) % uv.len()]);
                    let (x, y) = if axis == 0 { (a.0, b.0) } else { (a.1, b.1) };
                    let mut d = y - x;
                    d -= per * (d / per).round();
                    total += d;
                }
                (total / per).round() as i64
            };
            (wind(0, per.0), wind(1, per.1))
        })
        .collect()
}

/// Accept patches (nothing winds, no pole inside), bands (two loops wind
/// once around one periodic direction, no pole inside) and caps (one loop
/// winds once around u with one pole inside).
fn config_ok(g: &Geo, fi: usize, s: &Surface, loops: &[Vec<DVec3>]) -> Result<(), String> {
    let per = periods(s, g);
    let w = windings(s, loops, per);
    let ku = w.iter().filter(|x| x.0 != 0).count();
    let kv = w.iter().filter(|x| x.1 != 0).count();
    if w.iter().any(|x| x.0.abs() > 1 || x.1.abs() > 1) {
        return Err("a loop winds more than once around the surface".into());
    }
    let pts = poles(s, g);
    let near_loop = pts.iter().any(|p| loops.iter().flatten().any(|q| (*q - *p).length() < g.size * 1e-7));
    if near_loop {
        return Err("a pole lies on the face boundary".into());
    }
    let inside = pts.iter().filter(|p| g.point_in_face(fi, **p)).count();
    let closed_nurbs = matches!(s, Surface::Nurbs(_) | Surface::Extrusion { .. }) && (ku + kv) > 0;
    if closed_nurbs {
        return Err("band on a closed spline surface".into());
    }
    match (ku, kv, inside) {
        (0, 0, 0) | (2, 0, 0) | (0, 2, 0) | (1, 0, 1) => Ok(()),
        _ => Err(format!("unsupported periodic configuration (u-wraps {ku}, v-wraps {kv}, poles inside {inside})")),
    }
}
