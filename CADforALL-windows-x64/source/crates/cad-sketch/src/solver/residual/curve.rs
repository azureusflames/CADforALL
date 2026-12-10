//! Residuals involving curves: point-on-curve, tangency, normal.

use super::super::view::View;
use super::util::{line_dist, unit};
use crate::error::{SketchError, SketchResult};
use crate::geom::{closest_point, tangent_at};
use crate::model::Geometry;
use cad_core::{cross2, DVec2};

pub fn point_on_curve(v: &View, point: u64, curve: u64, out: &mut Vec<f64>) -> SketchResult<()> {
    let p = v.point(point)?;
    let r = match v.geom(curve)? {
        Geometry::Line { .. } => {
            let (a, b) = v.line(curve)?;
            line_dist(p, a, b)
        }
        Geometry::Circle { .. } | Geometry::Arc { .. } => {
            let (c, r) = v.circle(curve)?;
            (p - c).length() - r
        }
        Geometry::Ellipse { .. } => {
            let (c, m, b) = v.ellipse(curve)?;
            let q = ellipse_frame(p, c, m, b);
            (q.length() - 1.0) * m.length().min(b.abs())
        }
        Geometry::Spline { .. } => {
            let cv = v.curve(curve)?;
            let cp = closest_point(&cv, p);
            let t = unit(tangent_at(&cv, cp.t));
            cross2(t, p - cp.point)
        }
        Geometry::Point { .. } | Geometry::Text(_) => return Err(SketchError::WrongType { id: curve, expected: "curve" }),
    };
    out.push(r);
    Ok(())
}

/// Coordinates of `p` in the unit-circle frame of an ellipse.
fn ellipse_frame(p: DVec2, c: DVec2, major: DVec2, minor: f64) -> DVec2 {
    let a = major.length().max(1e-300);
    let e1 = major / a;
    let e2 = DVec2::new(-e1.y, e1.x);
    let d = p - c;
    DVec2::new(d.dot(e1) / a, d.dot(e2) / minor.abs().max(1e-300))
}

enum Kind {
    Line,
    Circ,
    Ellipse,
    Spline,
    Other,
}

fn kind(g: &Geometry) -> Kind {
    match g {
        Geometry::Line { .. } => Kind::Line,
        Geometry::Circle { .. } | Geometry::Arc { .. } => Kind::Circ,
        Geometry::Ellipse { .. } => Kind::Ellipse,
        Geometry::Spline { .. } => Kind::Spline,
        Geometry::Point { .. } | Geometry::Text(_) => Kind::Other,
    }
}

pub fn tangent(v: &View, a: u64, b: u64, internal: bool, out: &mut Vec<f64>) -> SketchResult<()> {
    let r = match (kind(v.geom(a)?), kind(v.geom(b)?)) {
        (Kind::Line, Kind::Circ) => line_circle(v, a, b)?,
        (Kind::Circ, Kind::Line) => line_circle(v, b, a)?,
        (Kind::Line, Kind::Ellipse) => line_ellipse(v, a, b)?,
        (Kind::Ellipse, Kind::Line) => line_ellipse(v, b, a)?,
        (Kind::Circ, Kind::Circ) => circle_circle(v, a, b, internal)?,
        (Kind::Spline, Kind::Line | Kind::Circ | Kind::Spline) | (Kind::Line | Kind::Circ, Kind::Spline) => endpoint_g1(v, a, b)?,
        _ => return Err(SketchError::Unsupported("tangent between these entity types".into())),
    };
    out.push(r);
    Ok(())
}

fn line_circle(v: &View, line: u64, circ: u64) -> SketchResult<f64> {
    let (a, b) = v.line(line)?;
    let (c, r) = v.circle(circ)?;
    if let Some(p) = shared_point(v, line, circ) {
        // well-conditioned form at a shared end point: radius perpendicular to the line
        return Ok(unit(b - a).dot(c - v.point(p)?));
    }
    Ok(line_dist(c, a, b).abs() - r)
}

fn circle_circle(v: &View, a: u64, b: u64, internal: bool) -> SketchResult<f64> {
    let (c1, r1) = v.circle(a)?;
    let (c2, r2) = v.circle(b)?;
    if let Some(p) = shared_point(v, a, b) {
        // centres collinear with the shared point
        let p = v.point(p)?;
        return Ok(cross2(unit(c1 - p), c2 - p));
    }
    let d = (c1 - c2).length();
    Ok(if internal { d - (r1 - r2).abs() } else { d - (r1 + r2) })
}

/// End point of `a` that is also an end point of `b` (same id or directly coincident).
fn shared_point(v: &View, a: u64, b: u64) -> Option<u64> {
    let (a0, a1) = v.geom(a).ok()?.endpoints()?;
    let (b0, b1) = v.geom(b).ok()?.endpoints()?;
    for p in [a0, a1] {
        for q in [b0, b1] {
            if p == q {
                return Some(p);
            }
        }
    }
    v.sk.constraints.values().find_map(|c| match c.kind {
        crate::model::ConstraintKind::Coincident { a: x, b: y }
            if ([a0, a1].contains(&x) && [b0, b1].contains(&y)) || ([a0, a1].contains(&y) && [b0, b1].contains(&x)) =>
        {
            Some(if [a0, a1].contains(&x) { x } else { y })
        }
        _ => None,
    })
}

fn line_ellipse(v: &View, line: u64, ell: u64) -> SketchResult<f64> {
    let (a, b) = v.line(line)?;
    let (c, m, minor) = v.ellipse(ell)?;
    let (qa, qb) = (ellipse_frame(a, c, m, minor), ellipse_frame(b, c, m, minor));
    Ok((line_dist(DVec2::ZERO, qa, qb).abs() - 1.0) * m.length().min(minor.abs()))
}

/// G1 continuity at the closest pair of curve end points.
fn endpoint_g1(v: &View, a: u64, b: u64) -> SketchResult<f64> {
    let (ca, cb) = (v.curve(a)?, v.curve(b)?);
    let ends = |c: &cad_geom::Curve2| [(c.start(), tangent_at(c, 0.0)), (c.end(), tangent_at(c, 1.0))];
    let (ea, eb) = (ends(&ca), ends(&cb));
    let mut best = (f64::MAX, DVec2::X, DVec2::X);
    for (pa, ta) in ea {
        for (pb, tb) in eb {
            let d = (pa - pb).length();
            if d < best.0 {
                best = (d, ta, tb);
            }
        }
    }
    Ok(cross2(unit(best.1), unit(best.2)))
}

pub fn normal(v: &View, line: u64, curve: u64, out: &mut Vec<f64>) -> SketchResult<()> {
    let (a, b) = v.line(line)?;
    let r = match v.geom(curve)? {
        Geometry::Circle { .. } | Geometry::Arc { .. } | Geometry::Ellipse { .. } => line_dist(v.center(curve)?, a, b),
        Geometry::Line { .. } => {
            let (c, d) = v.line(curve)?;
            unit(b - a).dot(unit(d - c))
        }
        _ => return Err(SketchError::Unsupported("normal to this entity type".into())),
    };
    out.push(r);
    Ok(())
}
