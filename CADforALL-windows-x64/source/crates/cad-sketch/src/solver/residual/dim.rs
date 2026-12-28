//! Dimensional residuals (value in internal units, converted with `inv_scale`).

use super::super::view::View;
use super::util::{line_dist, unit};
use crate::error::{SketchError, SketchResult};
use crate::model::Geometry;
use cad_core::{cross2, DVec2};
use cad_geom::curve2::arc_sweep;

fn sign_or_pos(x: f64) -> f64 {
    if x >= 0.0 { 1.0 } else { -1.0 }
}

/// Smooth Euclidean length of `d` whose finite-difference derivative around
/// `d_ref == 0` stays non-zero along `+X`.
fn smooth_len(d: DVec2, d_ref: DVec2) -> f64 {
    if d_ref.length_squared() > 1e-24 {
        d.length()
    } else {
        d.x
    }
}

pub fn distance(v: &View, a: u64, b: u64, value: f64, out: &mut Vec<f64>) -> SketchResult<()> {
    let target = value * v.inv_scale;
    let rv = v.ref_view();
    let (ga, gb) = (v.geom(a)?, v.geom(b)?);
    let d = match (ga, gb) {
        (Geometry::Point { .. }, Geometry::Point { .. }) => {
            smooth_len(v.point(a)? - v.point(b)?, rv.point(a)? - rv.point(b)?)
        }
        (Geometry::Point { .. }, Geometry::Line { .. }) => point_line(v, &rv, a, b)?,
        (Geometry::Line { .. }, Geometry::Point { .. }) => point_line(v, &rv, b, a)?,
        (Geometry::Line { .. }, Geometry::Line { .. }) => {
            let (a0, a1) = v.line(a)?;
            let (b0, b1) = v.line(b)?;
            let (ra0, ra1) = rv.line(a)?;
            let (rb0, rb1) = rv.line(b)?;
            let s = sign_or_pos(line_dist((ra0 + ra1) * 0.5, rb0, rb1));
            s * line_dist((a0 + a1) * 0.5, b0, b1)
        }
        (Geometry::Point { .. }, _) if gb.is_circular() => point_circle(v, &rv, a, b)?,
        (_, Geometry::Point { .. }) if ga.is_circular() => point_circle(v, &rv, b, a)?,
        (Geometry::Line { .. }, _) if gb.is_circular() => line_circle(v, &rv, a, b)?,
        (_, Geometry::Line { .. }) if ga.is_circular() => line_circle(v, &rv, b, a)?,
        _ => return Err(SketchError::Unsupported("distance between these entity types".into())),
    };
    out.push(d - target);
    Ok(())
}

fn point_line(v: &View, rv: &View, p: u64, l: u64) -> SketchResult<f64> {
    let (a, b) = v.line(l)?;
    let (ra, rb) = rv.line(l)?;
    let s = sign_or_pos(line_dist(rv.point(p)?, ra, rb));
    Ok(s * line_dist(v.point(p)?, a, b))
}

fn point_circle(v: &View, rv: &View, p: u64, c: u64) -> SketchResult<f64> {
    let (cc, r) = v.circle(c)?;
    let (rcc, rr) = rv.circle(c)?;
    let rad_d = smooth_len(v.point(p)? - cc, rv.point(p)? - rcc);
    let s = sign_or_pos((rv.point(p)? - rcc).length() - rr);
    Ok(s * (rad_d - r))
}

fn line_circle(v: &View, rv: &View, l: u64, c: u64) -> SketchResult<f64> {
    let (a, b) = v.line(l)?;
    let (cc, r) = v.circle(c)?;
    let (ra, rb) = rv.line(l)?;
    let (rcc, _) = rv.circle(c)?;
    let s = sign_or_pos(line_dist(rcc, ra, rb));
    Ok(s * line_dist(cc, a, b) - r)
}

/// Anchor point of an entity for horizontal / vertical distances.
fn anchor(v: &View, id: u64) -> SketchResult<DVec2> {
    match v.geom(id)? {
        Geometry::Point { .. } => v.point(id),
        Geometry::Line { .. } => Ok(v.line(id)?.0),
        _ => v.center(id),
    }
}

pub fn axis_distance(v: &View, a: u64, b: u64, axis: usize, value: f64, out: &mut Vec<f64>) -> SketchResult<()> {
    let d = anchor(v, b)? - anchor(v, a)?;
    let comp = if axis == 0 { d.x } else { d.y };
    let target = value * v.inv_scale;
    let rv = v.ref_view();
    let rd = anchor(&rv, b)? - anchor(&rv, a)?;
    let rcomp = if axis == 0 { rd.x } else { rd.y };
    out.push(sign_or_pos(rcomp) * comp - target);
    Ok(())
}

pub fn length(v: &View, id: u64, value: f64, out: &mut Vec<f64>) -> SketchResult<()> {
    let l = match v.geom(id)? {
        Geometry::Line { .. } => {
            let (a, b) = v.line(id)?;
            let rv = v.ref_view();
            let (ra, rb) = rv.line(id)?;
            smooth_len(b - a, rb - ra)
        }
        Geometry::Arc { center, start, end, ccw } => {
            let c = v.point(*center)?;
            let (s, e) = (v.point(*start)? - c, v.point(*end)? - c);
            s.length() * arc_sweep(s.y.atan2(s.x), e.y.atan2(e.x), *ccw).abs()
        }
        _ => return Err(SketchError::Unsupported("length of this entity type".into())),
    };
    out.push(l - value * v.inv_scale);
    Ok(())
}

pub fn radius(v: &View, id: u64, value: f64, factor: f64, out: &mut Vec<f64>) -> SketchResult<()> {
    let (_, r) = v.circle(id)?;
    out.push(r * factor - value * v.inv_scale);
    Ok(())
}

pub fn angle(v: &View, a: u64, b: u64, supplementary: bool, value: f64, out: &mut Vec<f64>) -> SketchResult<()> {
    let (a0, a1) = v.line(a)?;
    let (b0, b1) = v.line(b)?;
    let (da, db) = (unit(a1 - a0), unit(b1 - b0));
    let rv = v.ref_view();
    let (ra0, ra1) = rv.line(a)?;
    let (rb0, rb1) = rv.line(b)?;
    let (rda, rdb) = (unit(ra1 - ra0), unit(rb1 - rb0));
    let s_ref = cross2(rda, rdb);
    let th_ref = s_ref.abs().atan2(rda.dot(rdb));
    let sign = sign_or_pos(s_ref);
    let dphi_a = cross2(rda, da).atan2(rda.dot(da));
    let dphi_b = cross2(rdb, db).atan2(rdb.dot(db));
    let mut th = th_ref + sign * (dphi_b - dphi_a);
    if supplementary {
        th = std::f64::consts::PI - th;
    }
    out.push(th - value);
    Ok(())
}
