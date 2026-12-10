//! Curve–curve intersections: analytic for lines / circles / arcs, subdivision +
//! Newton refinement for ellipses and splines.

use super::closest::closest_point;
use super::intersect_generic::intersect_generic;
use cad_core::{cross2, DVec2};
use cad_geom::curve2::arc_sweep;
use cad_geom::Curve2;
use std::f64::consts::TAU;

/// One intersection: parameters on both curves and the point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveHit {
    pub ta: f64,
    pub tb: f64,
    pub point: DVec2,
}

/// All intersections of two bounded curves (tangential touches included, within `tol`).
pub fn intersect_curves(a: &Curve2, b: &Curve2, tol: f64) -> Vec<CurveHit> {
    let pts: Vec<DVec2> = match (a, b) {
        (Curve2::Line { a: a0, b: a1 }, Curve2::Line { a: b0, b: b1 }) => {
            return line_line_params(*a0, *a1, *b0, *b1)
                .and_then(|(ta, tb)| {
                    let ea = tol / (*a1 - *a0).length().max(1e-300);
                    let eb = tol / (*b1 - *b0).length().max(1e-300);
                    let ok = ta >= -ea && ta <= 1.0 + ea && tb >= -eb && tb <= 1.0 + eb;
                    ok.then(|| {
                        let (ta, tb) = (ta.clamp(0.0, 1.0), tb.clamp(0.0, 1.0));
                        CurveHit { ta, tb, point: a.point_at(ta) }
                    })
                })
                .into_iter()
                .collect();
        }
        (Curve2::Line { a: a0, b: a1 }, _) if circle_params(b).is_some() => {
            let (c, r) = circle_params(b).unwrap_or_default();
            line_circle_points(*a0, *a1, c, r, tol)
        }
        (_, Curve2::Line { .. }) if circle_params(a).is_some() => {
            return intersect_curves(b, a, tol).into_iter().map(|h| CurveHit { ta: h.tb, tb: h.ta, point: h.point }).collect();
        }
        _ if circle_params(a).is_some() && circle_params(b).is_some() => {
            let (c1, r1) = circle_params(a).unwrap_or_default();
            let (c2, r2) = circle_params(b).unwrap_or_default();
            circle_circle_points(c1, r1, c2, r2, tol)
        }
        _ => return intersect_generic(a, b, tol),
    };
    let mut out = Vec::new();
    for p in pts {
        let (ca, cb) = (closest_point(a, p), closest_point(b, p));
        if ca.distance <= tol * 2.0 && cb.distance <= tol * 2.0 {
            out.push(CurveHit { ta: ca.t, tb: cb.t, point: p });
        }
    }
    out
}

/// Centre and radius of a circle or arc.
pub fn circle_params(c: &Curve2) -> Option<(DVec2, f64)> {
    match c {
        Curve2::Circle { center, radius } | Curve2::Arc { center, radius, .. } => Some((*center, *radius)),
        _ => None,
    }
}

/// Parameters of the intersection of two infinite lines (None if parallel).
pub fn line_line_params(a0: DVec2, a1: DVec2, b0: DVec2, b1: DVec2) -> Option<(f64, f64)> {
    let (da, db) = (a1 - a0, b1 - b0);
    let denom = cross2(da, db);
    if denom.abs() <= 1e-14 * da.length() * db.length() || denom == 0.0 {
        return None;
    }
    let w = b0 - a0;
    Some((cross2(w, db) / denom, cross2(w, da) / denom))
}

/// Intersections of the infinite line through `a0, a1` with a full circle.
pub fn line_circle_points(a0: DVec2, a1: DVec2, c: DVec2, r: f64, tol: f64) -> Vec<DVec2> {
    let d = a1 - a0;
    let l = d.length();
    if l < 1e-300 {
        return vec![];
    }
    let u = d / l;
    let foot = a0 + u * (c - a0).dot(u);
    let dist = (foot - c).length();
    if (dist - r).abs() <= tol {
        return vec![foot];
    }
    if dist > r {
        return vec![];
    }
    let h = (r * r - dist * dist).max(0.0).sqrt();
    vec![foot - u * h, foot + u * h]
}

/// Intersections of two full circles.
pub fn circle_circle_points(c1: DVec2, r1: f64, c2: DVec2, r2: f64, tol: f64) -> Vec<DVec2> {
    let dv = c2 - c1;
    let d = dv.length();
    if d < tol {
        return vec![];
    }
    if d > r1 + r2 + tol || d < (r1 - r2).abs() - tol {
        return vec![];
    }
    let u = dv / d;
    let a = (d * d + r1 * r1 - r2 * r2) / (2.0 * d);
    let h2 = r1 * r1 - a * a;
    let tangent = (d - (r1 + r2)).abs() <= tol || (d - (r1 - r2).abs()).abs() <= tol;
    if tangent || h2 <= 0.0 {
        return vec![c1 + u * a];
    }
    let h = h2.sqrt();
    let n = DVec2::new(-u.y, u.x);
    vec![c1 + u * a + n * h, c1 + u * a - n * h]
}

/// Angular offset of angle `ang` from the start of an arc, measured in the arc's
/// direction, in [0, 2pi).
pub fn arc_offset(start: f64, end: f64, ccw: bool, ang: f64) -> f64 {
    let sw = arc_sweep(start, end, ccw);
    if sw > 0.0 { (ang - start).rem_euclid(TAU) } else { (start - ang).rem_euclid(TAU) }
}
