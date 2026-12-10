//! Arc and circle creation tools.

use crate::error::{SketchError, SketchResult};
use crate::geom::circle::circumcircle;
use crate::geom::tangent_at;
use crate::model::{Geometry, Sketch};
use cad_core::{cross2, DVec2};

/// Arc from `a` to `c` passing through `b`.
pub fn arc_3pt(sk: &mut Sketch, a: DVec2, b: DVec2, c: DVec2) -> SketchResult<u64> {
    let (center, _) = circumcircle(a, b, c).ok_or(SketchError::Degenerate("collinear arc points".into()))?;
    let ccw = cross2(b - a, c - b) > 0.0;
    Ok(sk.add_arc(center, a, c, ccw))
}

/// Circle through three points.
pub fn circle_3pt(sk: &mut Sketch, a: DVec2, b: DVec2, c: DVec2) -> SketchResult<u64> {
    let (center, r) = circumcircle(a, b, c).ok_or(SketchError::Degenerate("collinear circle points".into()))?;
    Ok(sk.add_circle(center, r))
}

/// Centre-point arc: radius from `start`, `end` gives the end direction.
pub fn center_point_arc(sk: &mut Sketch, center: DVec2, start: DVec2, end: DVec2, ccw: bool) -> SketchResult<u64> {
    if (start - center).length() < 1e-12 {
        return Err(SketchError::Degenerate("zero arc radius".into()));
    }
    Ok(sk.add_arc(center, start, end, ccw))
}

/// Arc starting at end point `from` of an existing line/arc, tangent to it,
/// ending at `end`. Adds a tangency constraint. Returns the arc id.
pub fn tangent_arc(sk: &mut Sketch, from: u64, end: DVec2) -> SketchResult<u64> {
    let p = sk.point_pos(from).ok_or(SketchError::UnknownEntity(from))?;
    let (curve, _) = sk
        .curves_at_point(from)
        .into_iter()
        .find(|(c, _)| matches!(sk.geometry(*c), Some(Geometry::Line { .. } | Geometry::Arc { .. })))
        .ok_or(SketchError::Unsupported("tangent arc needs a line or arc ending at the point".into()))?;
    let cv = sk.entity_curve(curve).ok_or(SketchError::UnknownEntity(curve))?;
    // direction leaving the existing curve at `p`
    let dir = if (cv.end() - p).length() <= (cv.start() - p).length() {
        tangent_at(&cv, 1.0)
    } else {
        -tangent_at(&cv, 0.0)
    }
    .normalize_or_zero();
    let n = DVec2::new(-dir.y, dir.x);
    let w = p - end;
    let denom = 2.0 * n.dot(w);
    if denom.abs() < 1e-12 * w.length_squared().max(1e-300) {
        return Err(SketchError::Degenerate("end point lies on the tangent line".into()));
    }
    let s = -w.length_squared() / denom;
    let center = p + n * s;
    let cpt = sk.add_point(center);
    let r = s.abs();
    let de = (end - center).normalize_or_zero();
    let ept = sk.add_point(center + de * r);
    let arc = sk.add_arc_between(cpt, from, ept, s > 0.0);
    sk.add_tangent(curve, arc);
    Ok(arc)
}
