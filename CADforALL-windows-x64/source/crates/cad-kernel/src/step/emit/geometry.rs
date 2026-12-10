//! Curve and surface entities.

use super::super::plan::fit::EdgeGeom;
use super::super::plan::hermite::BSpline3;
use super::super::writer::{real, ref_list, StepWriter};
use cad_core::DVec3;
use cad_geom::{Curve3, NurbsSurface, Surface};

pub fn line(w: &mut StepWriter, a: DVec3, b: DVec3) -> usize {
    let p = w.point(a);
    let len = (b - a).length();
    let d = w.direction(if len > 0.0 { b - a } else { DVec3::X });
    let v = w.add(format!("VECTOR('',#{d},{})", real(len.max(1e-12))));
    w.add(format!("LINE('',#{p},#{v})"))
}

pub fn circle(w: &mut StepWriter, center: DVec3, normal: DVec3, x: DVec3, r: f64) -> usize {
    let ax = w.axis2(center, normal, x);
    w.add(format!("CIRCLE('',#{ax},{})", real(r)))
}

fn ints(v: &[usize]) -> String {
    v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

fn reals(v: &[f64]) -> String {
    v.iter().map(|x| real(*x)).collect::<Vec<_>>().join(",")
}

/// Distinct knot values and their multiplicities.
pub fn knots_mults(knots: &[f64]) -> (Vec<f64>, Vec<usize>) {
    let mut vals: Vec<f64> = Vec::new();
    let mut mults: Vec<usize> = Vec::new();
    for &k in knots {
        match vals.last() {
            Some(&v) if (k - v).abs() <= 1e-12 * (1.0 + v.abs()) => *mults.last_mut().unwrap() += 1,
            _ => {
                vals.push(k);
                mults.push(1);
            }
        }
    }
    (vals, mults)
}

pub fn bspline_curve(w: &mut StepWriter, c: &BSpline3) -> usize {
    let ids: Vec<usize> = c.control.iter().map(|p| w.point(*p)).collect();
    let (k, m) = knots_mults(&c.knots);
    let closed = (c.control[0] - c.control[c.control.len() - 1]).length() < 1e-12;
    w.add(format!(
        "B_SPLINE_CURVE_WITH_KNOTS('',{},({}),.UNSPECIFIED.,{},.F.,({}),({}),.UNSPECIFIED.)",
        c.degree,
        ref_list(&ids),
        if closed { ".T." } else { ".F." },
        ints(&m),
        reals(&k)
    ))
}

/// Degree-1 curve through `pts` (chord-length parameters).
pub fn polyline_curve(w: &mut StepWriter, pts: &[DVec3]) -> usize {
    let ids: Vec<usize> = pts.iter().map(|p| w.point(*p)).collect();
    let mut knots = vec![0.0];
    for i in 1..pts.len() {
        knots.push(knots[i - 1] + (pts[i] - pts[i - 1]).length().max(1e-12));
    }
    let mut mults = vec![1; pts.len()];
    mults[0] = 2;
    *mults.last_mut().unwrap() = 2;
    w.add(format!(
        "B_SPLINE_CURVE_WITH_KNOTS('',1,({}),.POLYLINE_FORM.,.F.,.F.,({}),({}),.UNSPECIFIED.)",
        ref_list(&ids),
        ints(&mults),
        reals(&knots)
    ))
}

/// Curve entity of a fitted edge (not for `Segmented`).
pub fn edge_curve_geometry(w: &mut StepWriter, g: &EdgeGeom, pts: &[DVec3]) -> usize {
    match g {
        EdgeGeom::Line => line(w, pts[0], pts[pts.len() - 1]),
        EdgeGeom::Circle { center, normal, x_dir, radius } => circle(w, *center, *normal, *x_dir, *radius),
        EdgeGeom::Ellipse { center, normal, major, a, b } => {
            let ax = w.axis2(*center, *normal, *major);
            w.add(format!("ELLIPSE('',#{ax},{},{})", real(*a), real(*b)))
        }
        EdgeGeom::Spline(c) => bspline_curve(w, c),
        EdgeGeom::Polyline(q) | EdgeGeom::Segmented(q) => polyline_curve(w, q),
    }
}

/// Unbounded curve entity for a swept profile curve.
fn curve3(w: &mut StepWriter, c: &Curve3) -> usize {
    match c {
        Curve3::Line { a, b } => line(w, *a, *b),
        Curve3::Arc { center, normal, x_dir, radius, .. } => circle(w, *center, *normal, *x_dir, *radius),
        Curve3::Ellipse { center, major, minor, .. } => {
            let ax = w.axis2(*center, major.cross(*minor), *major);
            w.add(format!("ELLIPSE('',#{ax},{},{})", real(major.length()), real(minor.length())))
        }
        Curve3::Polyline(p) => polyline_curve(w, p),
        Curve3::BSpline(n) => nurbs_curve(w, n),
    }
}

/// (Rational) B-spline curve.
fn nurbs_curve(w: &mut StepWriter, n: &cad_geom::NurbsCurve3) -> usize {
    let ids: Vec<usize> = n.control.iter().map(|p| w.point(*p)).collect();
    let (k, m) = knots_mults(&n.knots);
    let head = format!("{},({}),.UNSPECIFIED.,.F.,.F.", n.degree, ref_list(&ids));
    let knots = format!("({}),({}),.UNSPECIFIED.", ints(&m), reals(&k));
    if !n.is_rational() {
        return w.add(format!("B_SPLINE_CURVE_WITH_KNOTS('',{head},{knots})"));
    }
    w.add(format!(
        "( BOUNDED_CURVE() B_SPLINE_CURVE({head}) B_SPLINE_CURVE_WITH_KNOTS({knots}) CURVE() GEOMETRIC_REPRESENTATION_ITEM() RATIONAL_B_SPLINE_CURVE(({})) REPRESENTATION_ITEM('') )",
        reals(&n.weights)
    ))
}

fn bspline_surface(w: &mut StepWriter, s: &NurbsSurface) -> usize {
    let rows: Vec<String> = (0..s.n_u)
        .map(|i| {
            let ids: Vec<usize> = (0..s.n_v).map(|j| w.point(s.control[i * s.n_v + j])).collect();
            format!("({})", ref_list(&ids))
        })
        .collect();
    let (ku, mu) = knots_mults(&s.knots_u);
    let (kv, mv) = knots_mults(&s.knots_v);
    let head = format!("{},{},({}),.UNSPECIFIED.,.F.,.F.,.F.", s.degree_u, s.degree_v, rows.join(","));
    let knots = format!("({}),({}),({}),({}),.UNSPECIFIED.", ints(&mu), ints(&mv), reals(&ku), reals(&kv));
    if s.weights.is_empty() {
        return w.add(format!("B_SPLINE_SURFACE_WITH_KNOTS('',{head},{knots})"));
    }
    let wrows: Vec<String> = (0..s.n_u)
        .map(|i| format!("({})", reals(&s.weights[i * s.n_v..(i + 1) * s.n_v])))
        .collect();
    w.add(format!(
        "( BOUNDED_SURFACE() B_SPLINE_SURFACE({head}) B_SPLINE_SURFACE_WITH_KNOTS({knots}) GEOMETRIC_REPRESENTATION_ITEM() RATIONAL_B_SPLINE_SURFACE(({})) REPRESENTATION_ITEM('') SURFACE() )",
        wrows.join(",")
    ))
}

/// Surface entity (None for faceted surfaces).
pub fn surface(w: &mut StepWriter, s: &Surface) -> Option<usize> {
    Some(match s {
        Surface::Plane(p) => {
            let ax = w.axis2(p.origin, p.normal, p.x_dir);
            w.add(format!("PLANE('',#{ax})"))
        }
        Surface::Cylinder { axis, ref_dir, radius } => {
            let ax = w.axis2(axis.origin, axis.dir, *ref_dir);
            w.add(format!("CYLINDRICAL_SURFACE('',#{ax},{})", real(*radius)))
        }
        Surface::Cone { axis, ref_dir, radius, half_angle } => {
            let (dir, ang) = if *half_angle < 0.0 { (-axis.dir, -half_angle) } else { (axis.dir, *half_angle) };
            let ax = w.axis2(axis.origin, dir, *ref_dir);
            if ang < 1e-12 {
                w.add(format!("CYLINDRICAL_SURFACE('',#{ax},{})", real(*radius)))
            } else {
                w.add(format!("CONICAL_SURFACE('',#{ax},{},{})", real(radius.max(0.0)), real(ang)))
            }
        }
        Surface::Sphere { center, dir, ref_dir, radius } => {
            let ax = w.axis2(*center, *dir, *ref_dir);
            w.add(format!("SPHERICAL_SURFACE('',#{ax},{})", real(*radius)))
        }
        Surface::Torus { center, dir, ref_dir, major, minor } => {
            let ax = w.axis2(*center, *dir, *ref_dir);
            w.add(format!("TOROIDAL_SURFACE('',#{ax},{},{})", real(*major), real(*minor)))
        }
        Surface::Extrusion { curve, dir } => {
            let c = curve3(w, curve);
            let d = w.direction(*dir);
            let v = w.add(format!("VECTOR('',#{d},{})", real(dir.length())));
            w.add(format!("SURFACE_OF_LINEAR_EXTRUSION('',#{c},#{v})"))
        }
        Surface::Revolution { curve, axis } => {
            let c = curve3(w, curve);
            let (o, d) = (w.point(axis.origin), w.direction(axis.dir));
            let a1 = w.add(format!("AXIS1_PLACEMENT('',#{o},#{d})"));
            w.add(format!("SURFACE_OF_REVOLUTION('',#{c},#{a1})"))
        }
        Surface::Nurbs(n) => bspline_surface(w, n),
        Surface::Faceted => return None,
    })
}

/// The written surface's natural normal at (a point near) `p`: outward
/// (away from axis / centre / tube) for the elementary surfaces as STEP
/// defines them, the parametric normal otherwise.
pub fn natural_normal(s: &Surface, p: DVec3) -> Option<DVec3> {
    let n = s.normal_at_point(p)?;
    let away = match s {
        Surface::Cylinder { axis, .. } | Surface::Cone { axis, .. } => {
            let d = axis.dir.normalize();
            let q = p - axis.origin;
            Some(q - d * q.dot(d))
        }
        Surface::Sphere { center, .. } => Some(p - *center),
        Surface::Torus { center, dir, major, .. } => {
            let d = dir.normalize();
            let q = p - *center;
            let rad = (q - d * q.dot(d)).normalize_or_zero();
            Some(q - rad * *major)
        }
        _ => None,
    };
    Some(match away {
        Some(a) if n.dot(a) < 0.0 => -n,
        _ => n,
    })
}
