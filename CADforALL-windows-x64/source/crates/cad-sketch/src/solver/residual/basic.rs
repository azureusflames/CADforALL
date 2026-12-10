//! Non-dimensional geometric residuals.

use super::super::view::View;
use super::curve::point_on_curve;
use super::util::{line_dist, unit};
use crate::error::{SketchError, SketchResult};
use crate::model::Geometry;
use cad_core::cross2;

pub fn coincident(v: &View, a: u64, b: u64, out: &mut Vec<f64>) -> SketchResult<()> {
    let (ga, gb) = (v.geom(a)?, v.geom(b)?);
    match (ga.is_point(), gb.is_point()) {
        (true, true) => {
            let d = v.point(a)? - v.point(b)?;
            out.extend([d.x, d.y]);
            Ok(())
        }
        (true, false) => point_on_curve(v, a, b, out),
        (false, true) => point_on_curve(v, b, a, out),
        _ => Err(SketchError::Unsupported("coincident between two curves".into())),
    }
}

pub fn parallel(v: &View, a: u64, b: u64, out: &mut Vec<f64>) -> SketchResult<()> {
    let (a0, a1) = v.line(a)?;
    let (b0, b1) = v.line(b)?;
    out.push(cross2(unit(a1 - a0), unit(b1 - b0)));
    Ok(())
}

pub fn perpendicular(v: &View, a: u64, b: u64, out: &mut Vec<f64>) -> SketchResult<()> {
    let (a0, a1) = v.line(a)?;
    let (b0, b1) = v.line(b)?;
    out.push(unit(a1 - a0).dot(unit(b1 - b0)));
    Ok(())
}

pub fn collinear(v: &View, a: u64, b: u64, out: &mut Vec<f64>) -> SketchResult<()> {
    let (a0, a1) = v.line(a)?;
    let (b0, b1) = v.line(b)?;
    out.push(line_dist(b0, a0, a1));
    out.push(line_dist(b1, a0, a1));
    Ok(())
}

/// Length of a line or radius of a circle/arc.
fn size(v: &View, id: u64) -> SketchResult<(bool, f64)> {
    match v.geom(id)? {
        Geometry::Line { .. } => {
            let (a, b) = v.line(id)?;
            Ok((true, (b - a).length()))
        }
        Geometry::Circle { .. } | Geometry::Arc { .. } => Ok((false, v.circle(id)?.1)),
        _ => Err(SketchError::Unsupported("equal needs lines or circles/arcs".into())),
    }
}

pub fn equal(v: &View, a: u64, b: u64, out: &mut Vec<f64>) -> SketchResult<()> {
    let (la, sa) = size(v, a)?;
    let (lb, sb) = size(v, b)?;
    if la != lb {
        return Err(SketchError::Unsupported("equal between a line and a circle".into()));
    }
    out.push(sa - sb);
    Ok(())
}

pub fn midpoint(v: &View, point: u64, line: u64, out: &mut Vec<f64>) -> SketchResult<()> {
    let p = v.point(point)?;
    let (a, b) = v.line(line)?;
    let d = p - (a + b) * 0.5;
    out.extend([d.x, d.y]);
    Ok(())
}

pub fn symmetric(v: &View, a: u64, b: u64, axis: u64, out: &mut Vec<f64>) -> SketchResult<()> {
    let (pa, pb) = (v.point(a)?, v.point(b)?);
    let (l0, l1) = v.line(axis)?;
    let m = (pa + pb) * 0.5;
    out.push(line_dist(m, l0, l1));
    out.push((pb - pa).dot(unit(l1 - l0)));
    Ok(())
}

pub fn fix(v: &View, entity: u64, values: &[f64], out: &mut Vec<f64>) -> SketchResult<()> {
    let keys = v.sk.deep_params(entity);
    if keys.len() != values.len() {
        return Err(SketchError::Degenerate("fix constraint value count mismatch".into()));
    }
    for (k, val) in keys.iter().zip(values) {
        out.push(v.val(k.entity, k.slot)? - val * v.inv_scale);
    }
    Ok(())
}
