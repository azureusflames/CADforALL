//! Seam edges for band faces on periodic surfaces (cylinder, cone, sphere,
//! torus) bounded by two closed circles: the face is cut along an
//! iso-parameter curve between the circles (the OCCT convention; the seam
//! edge is used twice in one loop), which every reader maps to a simple
//! rectangle in parameter space.

use super::fit::EdgeGeom;
use super::setup::Closed;
use super::{Geo, Plan};
use crate::solid::OrientedEdge;
use cad_core::DVec3;
use cad_geom::Surface;
use std::collections::HashMap;
use std::f64::consts::TAU;

/// Seam curve from the vertex on the first circle to the one on the second.
#[derive(Clone, Debug)]
pub enum SeamGeom {
    Line,
    /// Arc counter-clockwise about `normal` from the first to the second vertex.
    Arc { center: DVec3, normal: DVec3, radius: f64 },
}

#[derive(Clone, Debug)]
pub struct Seam {
    /// Closed circle edges: the seam runs from `e1`'s vertex to `e2`'s.
    pub e1: usize,
    pub e2: usize,
    pub geom: SeamGeom,
}

fn wrap(x: f64) -> f64 {
    x - TAU * (x / TAU).round()
}

/// Which parameter the circles wind around: 0 = u, 1 = v (torus tube).
fn axis_of(s: &Surface, c1: &[DVec3]) -> usize {
    if let Surface::Torus { .. } = s {
        let uv: Vec<(f64, f64)> = c1.iter().filter_map(|p| s.project(*p)).collect();
        let var = |f: &dyn Fn(&(f64, f64)) -> f64| {
            let mut t = 0.0;
            for w in uv.windows(2) {
                t += wrap(f(&w[1]) - f(&w[0])).abs();
            }
            t
        };
        if var(&|x| x.1) > var(&|x| x.0) {
            return 1;
        }
    }
    0
}

/// Point on circle `g` where the winding parameter equals `target`.
fn iso_point(s: &Surface, g: &EdgeGeom, axis: usize, target: f64) -> Option<DVec3> {
    let EdgeGeom::Circle { center, normal, x_dir, radius } = g else { return None };
    let y = normal.cross(*x_dir);
    let at = |t: f64| *center + (*x_dir * t.cos() + y * t.sin()) * *radius;
    let f = |t: f64| -> Option<f64> {
        let (u, v) = s.project(at(t))?;
        let x = if axis == 0 { u } else { v };
        Some(wrap(x - target))
    };
    let n = 144;
    for k in 0..n {
        let (t0, t1) = (TAU * k as f64 / n as f64, TAU * (k + 1) as f64 / n as f64);
        let (f0, f1) = (f(t0)?, f(t1)?);
        if f0.abs() < 1e-12 {
            return Some(at(t0));
        }
        if f0.signum() != f1.signum() && (f1 - f0).abs() < 1.0 {
            let (mut a, mut b, mut fa) = (t0, t1, f0);
            for _ in 0..60 {
                let m = 0.5 * (a + b);
                let fm = f(m)?;
                if fm.signum() == fa.signum() {
                    a = m;
                    fa = fm;
                } else {
                    b = m;
                }
            }
            return Some(at(0.5 * (a + b)));
        }
    }
    None
}

/// Seam geometry between `pa` and `pb` (iso-curve through the face).
fn seam_geom(g: &Geo, fi: usize, s: &Surface, axis: usize, pa: DVec3, pb: DVec3) -> Option<SeamGeom> {
    let arc = |center: DVec3, n0: DVec3| -> Option<SeamGeom> {
        let radius = (pa - center).length();
        if ((pb - center).length() - radius).abs() > radius * 1e-6 + 1e-9 {
            return None;
        }
        // Of the two arcs from pa to pb, take the one through the face.
        for n in [n0, -n0] {
            let (a, b) = (pa - center, pb - center);
            let mut sweep = a.cross(b).dot(n).atan2(a.dot(b));
            if sweep < 0.0 {
                sweep += TAU;
            }
            let y = n.cross(a.normalize());
            let mid = center + (a.normalize() * (sweep / 2.0).cos() + y * (sweep / 2.0).sin()) * radius;
            if g.point_in_face(fi, mid) {
                return Some(SeamGeom::Arc { center, normal: n, radius });
            }
        }
        None
    };
    match s {
        Surface::Cylinder { .. } | Surface::Cone { .. } => Some(SeamGeom::Line),
        Surface::Sphere { center, .. } => {
            let n = (pa - *center).cross(pb - *center).try_normalize()?;
            arc(*center, n)
        }
        Surface::Torus { center, dir, major, .. } => {
            let d = dir.normalize();
            if axis == 0 {
                // Iso-u: minor circle in the meridian plane of pa.
                let q = pa - *center;
                let rad = (q - d * q.dot(d)).try_normalize()?;
                arc(*center + rad * *major, rad.cross(d))
            } else {
                // Iso-v: circle about the axis at pa's height.
                let h = (pa - *center).dot(d);
                arc(*center + d * h, d)
            }
        }
        _ => None,
    }
}

/// Choose seams for all band faces bounded by two closed circles,
/// re-pinning the circles' start vertices (each closed edge's vertex is
/// fixed once; a face whose two circles are already fixed inconsistently
/// keeps a seamless band).
pub fn choose_seams(g: &Geo, p: &mut Plan) -> HashMap<usize, Seam> {
    let s = g.s;
    let mut pinned: HashMap<usize, DVec3> = HashMap::new();
    let mut seams = HashMap::new();
    for (fi, f) in s.faces.iter().enumerate() {
        let Some(st) = &p.setups[fi] else { continue };
        let surf = st.surface.clone();
        if !matches!(surf, Surface::Cylinder { .. } | Surface::Cone { .. } | Surface::Sphere { .. } | Surface::Torus { .. })
            || st.closed != Closed::No
            || f.loops.len() != 2
        {
            continue;
        }
        let single = |l: &Vec<OrientedEdge>| match l.as_slice() {
            [oe] if s.edges[oe.edge].is_closed() && matches!(p.edges[oe.edge].geom, EdgeGeom::Circle { .. }) => Some(oe.edge),
            _ => None,
        };
        let (Some(e1), Some(e2)) = (single(&f.loops[0]), single(&f.loops[1])) else { continue };
        let axis = axis_of(&surf, &p.edges[e1].points);
        let (a, b) = if pinned.contains_key(&e2) && !pinned.contains_key(&e1) { (e2, e1) } else { (e1, e2) };
        let pa = pinned.get(&a).copied().unwrap_or(p.edges[a].points[0]);
        let Some((u, v)) = surf.project(pa) else { continue };
        let Some(pb) = iso_point(&surf, &p.edges[b].geom, axis, if axis == 0 { u } else { v }) else { continue };
        if let Some(q) = pinned.get(&b)
            && (*q - pb).length() > p.tol * 0.1
        {
            continue;
        }
        let Some(geom) = seam_geom(g, fi, &surf, axis, pa, pb) else { continue };
        pin(p, a, pa);
        pin(p, b, pb);
        pinned.insert(a, pa);
        pinned.insert(b, pb);
        seams.insert(fi, Seam { e1: a, e2: b, geom });
    }
    seams
}

/// Move the start point of closed circle edge `e` to `q`.
fn pin(p: &mut Plan, e: usize, q: DVec3) {
    let fe = &mut p.edges[e];
    if let EdgeGeom::Circle { center, normal, x_dir, .. } = &mut fe.geom {
        let v = q - *center;
        *x_dir = (v - *normal * v.dot(*normal)).normalize();
        let n = fe.points.len() - 1;
        fe.points[0] = q;
        fe.points[n] = q;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::Axis;

    #[test]
    fn iso_point_on_coaxial_circle() {
        let s = Surface::cylinder(Axis::new(DVec3::ZERO, DVec3::Z), 5.0);
        let g = EdgeGeom::Circle { center: DVec3::new(0.0, 0.0, 3.0), normal: -DVec3::Z, x_dir: DVec3::X, radius: 5.0 };
        let p = DVec3::new(0.0, 5.0, 0.0);
        let (u, _) = s.project(p).unwrap();
        let q = iso_point(&s, &g, 0, u).unwrap();
        assert!(q.abs_diff_eq(DVec3::new(0.0, 5.0, 3.0), 1e-9), "{q:?}");
        let s = Surface::Cylinder { axis: Axis::new(DVec3::new(0.0, 0.0, -40.0), DVec3::Z), ref_dir: DVec3::X, radius: 8.0 };
        let g = EdgeGeom::Circle {
            center: DVec3::new(3.0531133177191805e-16, -2.1231931143783637e-15, 23.685438564653985),
            normal: DVec3::new(1.9038984150884583e-14, 9.44250821909821e-16, -1.0),
            x_dir: DVec3::new(0.9984344556112168, 0.055934227878225065, 4.884981308350689e-15),
            radius: 8.0,
        };
        assert!(iso_point(&s, &g, 0, 0.055963435341474035).is_some());
    }
}
