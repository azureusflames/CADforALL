//! Dimensional residuals (value in internal units, converted with `inv_scale`).

use super::super::view::View;
use super::util::{line_dist, unit};
use crate::error::{SketchError, SketchResult};
use crate::model::Geometry;
use cad_core::{cross2, DVec2};
use cad_geom::curve2::arc_sweep;

pub fn distance(v: &View, a: u64, b: u64, value: f64, out: &mut Vec<f64>) -> SketchResult<()> {
    let target = value * v.inv_scale;
    let (ga, gb) = (v.geom(a)?, v.geom(b)?);
    let d = match (ga, gb) {
        (Geometry::Point { .. }, Geometry::Point { .. }) => (v.point(a)? - v.point(b)?).length(),
        (Geometry::Point { .. }, Geometry::Line { .. }) => point_line(v, a, b)?,
        (Geometry::Line { .. }, Geometry::Point { .. }) => point_line(v, b, a)?,
        (Geometry::Line { .. }, Geometry::Line { .. }) => {
            let (a0, a1) = v.line(a)?;
            let (b0, b1) = v.line(b)?;
            line_dist((a0 + a1) * 0.5, b0, b1).abs()
        }
        (Geometry::Point { .. }, _) if gb.is_circular() => point_circle(v, a, b)?,
        (_, Geometry::Point { .. }) if ga.is_circular() => point_circle(v, b, a)?,
        (Geometry::Line { .. }, _) if gb.is_circular() => line_circle(v, a, b)?,
        (_, Geometry::Line { .. }) if ga.is_circular() => line_circle(v, b, a)?,
        _ => return Err(SketchError::Unsupported("distance between these entity types".into())),
    };
    out.push(d - target);
    Ok(())
}

fn point_line(v: &View, p: u64, l: u64) -> SketchResult<f64> {
    let (a, b) = v.line(l)?;
    Ok(line_dist(v.point(p)?, a, b).abs())
}

fn point_circle(v: &View, p: u64, c: u64) -> SketchResult<f64> {
    let (cc, r) = v.circle(c)?;
    Ok(((v.point(p)? - cc).length() - r).abs())
}

fn line_circle(v: &View, l: u64, c: u64) -> SketchResult<f64> {
    let (a, b) = v.line(l)?;
    let (cc, r) = v.circle(c)?;
    Ok(line_dist(cc, a, b).abs() - r)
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
    out.push(comp.abs() - value * v.inv_scale);
    Ok(())
}

pub fn length(v: &View, id: u64, value: f64, out: &mut Vec<f64>) -> SketchResult<()> {
    let l = match v.geom(id)? {
        Geometry::Line { .. } => {
            let (a, b) = v.line(id)?;
            (b - a).length()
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
    let mut th = cross2(da, db).abs().atan2(da.dot(db));
    if supplementary {
        th = std::f64::consts::PI - th;
    }
    out.push(th - value);
    Ok(())
}
