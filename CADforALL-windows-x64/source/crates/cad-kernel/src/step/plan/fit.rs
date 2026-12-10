//! Exact edge curves: refine the edge's points onto both adjacent surfaces,
//! then recognise a line, circle or ellipse, else interpolate a C¹ cubic
//! B-spline (tangents from the surface normals), adaptively refined until
//! it lies on both surfaces within tolerance.

use super::hermite::{bessel_tangents, hermite, BSpline3};
use super::refine::{dist, foot, onto_all};
use cad_core::DVec3;
use cad_geom::Surface;
use std::f64::consts::TAU;

/// Geometry of a written edge (direction = the solid edge's point order).
#[derive(Clone, Debug)]
pub enum EdgeGeom {
    Line,
    /// STEP CIRCLE: centre, axis (counter-clockwise = edge direction), x axis.
    Circle { center: DVec3, normal: DVec3, x_dir: DVec3, radius: f64 },
    Ellipse { center: DVec3, normal: DVec3, major: DVec3, a: f64, b: f64 },
    Spline(BSpline3),
    /// Degree-1 B-spline through the points (on faceted / bilinear grids).
    Polyline(Vec<DVec3>),
    /// One LINE edge per segment between mesh points (next to faces
    /// written as facets).
    Segmented(Vec<DVec3>),
}

/// Result of fitting one edge: geometry and its end points.
#[derive(Clone, Debug)]
pub struct FittedEdge {
    pub geom: EdgeGeom,
    /// Refined points (first/last = vertex positions).
    pub points: Vec<DVec3>,
}

/// Fit an edge lying on surfaces `a` and `b`. `pts` are the mesh points
/// in edge order with the (already refined) end points substituted.
/// `closed`: first point == last point (closed edge).
pub fn fit_edge(a: &Surface, b: &Surface, pts: &[DVec3], closed: bool, tol: f64) -> Option<FittedEdge> {
    let n = pts.len();
    let mut p: Vec<DVec3> = Vec::with_capacity(n);
    for (i, q) in pts.iter().enumerate() {
        if i == 0 || i == n - 1 {
            p.push(*q);
            continue;
        }
        let (x, err) = onto_all(&[a, b], *q);
        // Tangent surfaces (fillet junctions) converge only to within `tol`.
        if err > tol {
            return None;
        }
        p.push(x);
    }
    if closed {
        let last = p.len() - 1;
        p[last] = p[0];
    }
    let on_both = |x: DVec3| dist(a, x).max(dist(b, x)) <= tol;
    if !closed && p.len() >= 2 && line_ok(&p, tol) && (0..8).all(|k| on_both(p[0].lerp(p[n - 1], (k as f64 + 0.5) / 8.0))) {
        return Some(FittedEdge { geom: EdgeGeom::Line, points: p });
    }
    if let Some(g) = circle(&p, closed, tol)
        && sample(&g, &p, 6).iter().all(|x| on_both(*x))
    {
        return Some(FittedEdge { geom: g, points: p });
    }
    if let Some(g) = ellipse(a, b, &p, tol).or_else(|| ellipse(b, a, &p, tol))
        && sample(&g, &p, 6).iter().all(|x| on_both(*x))
    {
        return Some(FittedEdge { geom: g, points: p });
    }
    spline(a, b, p, tol)
}

fn line_ok(p: &[DVec3], tol: f64) -> bool {
    let (a, b) = (p[0], p[p.len() - 1]);
    let d = b - a;
    d.length() > tol && p.iter().all(|q| (*q - a).cross(d).length() / d.length() <= tol * 0.5)
}

/// Circle through the points (plane by Newell normal, Kasa fit).
fn circle(p: &[DVec3], closed: bool, tol: f64) -> Option<EdgeGeom> {
    let m = if closed { p.len() - 1 } else { p.len() };
    if m < 3 {
        return None;
    }
    let pts = &p[..m];
    let mean = pts.iter().copied().sum::<DVec3>() / m as f64;
    let mut nrm = DVec3::ZERO;
    for i in 0..m {
        nrm += (pts[i] - mean).cross(pts[(i + 1) % m] - mean);
    }
    if !closed {
        // Open arc: close the polygon through the chord for the normal.
        nrm = DVec3::ZERO;
        for i in 0..m - 1 {
            nrm += (pts[i] - mean).cross(pts[i + 1] - mean);
        }
        nrm += (pts[m - 1] - mean).cross(pts[0] - mean);
    }
    let nrm = nrm.try_normalize()?;
    if pts.iter().any(|q| (*q - mean).dot(nrm).abs() > tol * 0.5) {
        return None;
    }
    let x = cad_core::any_perpendicular(nrm);
    let y = nrm.cross(x);
    let mut mm = cad_core::DMat3::ZERO;
    let mut rhs = DVec3::ZERO;
    for q in pts {
        let d = *q - mean;
        let (u, v) = (d.dot(x), d.dot(y));
        let row = DVec3::new(u, v, 1.0);
        mm += cad_core::DMat3::from_cols(row * u, row * v, row);
        rhs -= row * (u * u + v * v);
    }
    if mm.determinant().abs() < 1e-300 {
        return None;
    }
    let sol = mm.inverse() * rhs;
    let center = mean + x * (-sol.x / 2.0) + y * (-sol.y / 2.0);
    let r = pts.iter().map(|q| (*q - center).length()).sum::<f64>() / m as f64;
    if !r.is_finite() || pts.iter().any(|q| ((*q - center).length() - r).abs() > tol * 0.5) {
        return None;
    }
    // Orient the axis so the points run counter-clockwise.
    let mut sweep = 0.0;
    for w in p.windows(2) {
        let (u, v) = (w[0] - center, w[1] - center);
        sweep += u.cross(v).dot(nrm).atan2(u.dot(v));
    }
    let normal = if sweep < 0.0 { -nrm } else { nrm };
    if closed && sweep.abs() < TAU * 0.99 {
        return None;
    }
    if !closed && sweep.abs() >= TAU - 1e-9 {
        return None;
    }
    let x_dir = (p[0] - center).normalize();
    Some(EdgeGeom::Circle { center, normal, x_dir, radius: r })
}

/// Plane ∩ cylinder ellipse (`a` plane, `b` cylinder).
fn ellipse(a: &Surface, b: &Surface, p: &[DVec3], tol: f64) -> Option<EdgeGeom> {
    let (Surface::Plane(pl), Surface::Cylinder { axis, radius, .. }) = (a, b) else { return None };
    let d = axis.dir.normalize();
    let n = pl.normal.normalize();
    let c = n.dot(d);
    if c.abs() < 1e-6 || c.abs() > 1.0 - 1e-9 {
        return None; // parallel (lines) or perpendicular (circle, handled above)
    }
    let t = n.dot(pl.origin - axis.origin) / c;
    let center = axis.origin + d * t;
    let minor_dir = n.cross(d).normalize();
    let major_dir = minor_dir.cross(n).normalize();
    let (ra, rb) = (*radius / c.abs(), *radius);
    let on = |q: DVec3| {
        let v = q - center;
        let (x, y) = (v.dot(major_dir) / ra, v.dot(minor_dir) / rb);
        ((x * x + y * y).sqrt() - 1.0).abs() * rb <= tol * 0.5 && v.dot(n).abs() <= tol * 0.5
    };
    if !p.iter().all(|q| on(*q)) {
        return None;
    }
    let mut sweep = 0.0;
    for w in p.windows(2) {
        let (u, v) = (w[0] - center, w[1] - center);
        sweep += u.cross(v).dot(n).atan2(u.dot(v));
    }
    let normal = if sweep < 0.0 { -n } else { n };
    Some(EdgeGeom::Ellipse { center, normal, major: major_dir, a: ra, b: rb })
}

/// Hermite spline with tangents n_a × n_b, refined by inserting projected
/// mid-points until mid-span samples lie on both surfaces.
fn spline(a: &Surface, b: &Surface, mut p: Vec<DVec3>, tol: f64) -> Option<FittedEdge> {
    for _round in 0..6 {
        let t = tangents(a, b, &p);
        let c = hermite(&p, &t);
        let mut ins: Vec<(usize, DVec3)> = Vec::new();
        let mut s = c.knots[3];
        let mut ok = true;
        for i in 0..p.len() - 1 {
            let h = (p[i + 1] - p[i]).length().max(1e-12);
            let mut bad = false;
            for k in [0.25, 0.5, 0.75] {
                let q = c.eval(s + h * k);
                if dist(a, q).max(dist(b, q)) > tol {
                    bad = true;
                }
            }
            if bad {
                ok = false;
                let (m, err) = onto_all(&[a, b], c.eval(s + h * 0.5));
                if err > tol || h < tol {
                    return None;
                }
                ins.push((i + 1, m));
            }
            s += h;
        }
        if ok {
            return Some(FittedEdge { geom: EdgeGeom::Spline(c), points: p });
        }
        for (i, m) in ins.into_iter().rev() {
            p.insert(i, m);
        }
        if p.len() > 20000 {
            return None;
        }
    }
    None
}

/// Unit tangents along the points: intersection direction n_a × n_b where
/// the surfaces are transverse, finite differences otherwise.
fn tangents(a: &Surface, b: &Surface, p: &[DVec3]) -> Vec<DVec3> {
    let fd = bessel_tangents(p);
    p.iter()
        .zip(&fd)
        .map(|(q, f)| {
            let (Some((_, na)), Some((_, nb))) = (foot(a, *q), foot(b, *q)) else { return *f };
            let t = na.cross(nb);
            if t.length() < 0.2 {
                return *f;
            }
            let t = t.normalize();
            if t.dot(*f) < 0.0 { -t } else { t }
        })
        .collect()
}

/// Points along a geometry between consecutive edge points (`k` per span),
/// used for on-surface checks.
pub fn sample(g: &EdgeGeom, p: &[DVec3], k: usize) -> Vec<DVec3> {
    let mut out = Vec::new();
    match g {
        EdgeGeom::Line => {
            let (a, b) = (p[0], p[p.len() - 1]);
            for i in 0..=4 * k {
                out.push(a.lerp(b, i as f64 / (4 * k) as f64));
            }
        }
        EdgeGeom::Circle { center, normal, x_dir, radius } => {
            let y = normal.cross(*x_dir);
            let ang = |q: DVec3| {
                let v = q - *center;
                v.dot(y).atan2(v.dot(*x_dir))
            };
            for w in p.windows(2) {
                let (t0, mut t1) = (ang(w[0]), ang(w[1]));
                while t1 < t0 - 1e-12 {
                    t1 += TAU;
                }
                for j in 0..k {
                    let t = t0 + (t1 - t0) * (j as f64 + 0.5) / k as f64;
                    out.push(*center + (*x_dir * t.cos() + y * t.sin()) * *radius);
                }
            }
        }
        EdgeGeom::Ellipse { center, normal, major, a, b } => {
            let minor = normal.cross(*major);
            let ang = |q: DVec3| {
                let v = q - *center;
                (v.dot(minor) / b).atan2(v.dot(*major) / a)
            };
            for w in p.windows(2) {
                let (t0, mut t1) = (ang(w[0]), ang(w[1]));
                while t1 < t0 - 1e-12 {
                    t1 += TAU;
                }
                for j in 0..k {
                    let t = t0 + (t1 - t0) * (j as f64 + 0.5) / k as f64;
                    out.push(*center + *major * (a * t.cos()) + minor * (b * t.sin()));
                }
            }
        }
        EdgeGeom::Spline(c) => {
            let (lo, hi) = c.domain();
            let m = (p.len() - 1) * k;
            for i in 0..=m {
                out.push(c.eval(lo + (hi - lo) * i as f64 / m as f64));
            }
        }
        EdgeGeom::Polyline(q) | EdgeGeom::Segmented(q) => {
            for w in q.windows(2) {
                for j in 0..=k {
                    out.push(w[0].lerp(w[1], j as f64 / k as f64));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::{Axis, Plane};

    fn noisy_ring(r: f64, z: f64, n: usize, closed: bool) -> Vec<DVec3> {
        let m = if closed { n } else { n / 2 };
        let mut v: Vec<DVec3> = (0..=m).map(|i| {
            let a = TAU * i as f64 / n as f64;
            DVec3::new(r * a.cos(), r * a.sin(), z) * (1.0 + 1e-4 * (i as f64 * 1.7).sin())
        }).collect();
        if closed {
            v[n] = v[0];
        }
        v
    }

    #[test]
    fn sphere_cylinder_is_circle() {
        let sph = Surface::sphere(DVec3::ZERO, 10.0);
        let cyl = Surface::cylinder(Axis::new(DVec3::ZERO, DVec3::Z), 6.0);
        let mut pts = noisy_ring(6.0, 8.0, 40, true);
        // End points must already be exact (vertex positions).
        let (p0, _) = onto_all(&[&sph, &cyl], pts[0]);
        pts[0] = p0;
        pts[40] = p0;
        let f = fit_edge(&sph, &cyl, &pts, true, 1e-5).unwrap();
        match f.geom {
            EdgeGeom::Circle { radius, center, .. } => {
                assert!((radius - 6.0).abs() < 1e-8 && (center.z - 8.0).abs() < 1e-8);
            }
            g => panic!("{g:?}"),
        }
    }

    #[test]
    fn oblique_plane_cylinder_is_ellipse_and_cylinders_give_spline() {
        let cyl = Surface::cylinder(Axis::new(DVec3::ZERO, DVec3::Z), 5.0);
        let pl = Surface::Plane(Plane::from_normal(DVec3::ZERO, DVec3::new(0.0, 1.0, 1.0)));
        let pts: Vec<DVec3> = (0..=20).map(|i| {
            let a = std::f64::consts::PI * i as f64 / 20.0;
            let (x, y) = (5.0 * a.cos(), 5.0 * a.sin());
            DVec3::new(x, y, -y)
        }).collect();
        let f = fit_edge(&pl, &cyl, &pts, false, 1e-5).unwrap();
        assert!(matches!(f.geom, EdgeGeom::Ellipse { .. }), "{:?}", f.geom);
        // Two perpendicular cylinders (Steinmetz curve): spline.
        let c2 = Surface::cylinder(Axis::new(DVec3::ZERO, DVec3::X), 6.0);
        let pts: Vec<DVec3> = (0..=16).map(|i| {
            let a = -1.2 + 2.4 * i as f64 / 16.0;
            let (x, y) = (5.0 * a.sin(), -5.0 * a.cos());
            let z = (36.0 - y * y).sqrt();
            DVec3::new(x, y, z)
        }).collect();
        let f = fit_edge(&cyl, &c2, &pts, false, 1e-5).unwrap();
        assert!(matches!(f.geom, EdgeGeom::Spline(_)));
        for q in sample(&f.geom, &f.points, 7) {
            assert!(dist(&cyl, q) < 1e-5 && dist(&c2, q) < 1e-5);
        }
    }
}
