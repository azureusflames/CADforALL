//! Residual equations of constraints (all in normalised units).

mod basic;
mod curve;
mod dim;
mod util;

use super::view::View;
use crate::error::SketchResult;
use crate::model::ConstraintKind;

/// Append the residuals of a constraint to `out`. `value` is the dimension value
/// in internal units (mm / rad); it is ignored by non-dimensional kinds.
pub(crate) fn eval(kind: &ConstraintKind, value: f64, v: &View, out: &mut Vec<f64>) -> SketchResult<()> {
    use ConstraintKind::*;
    match kind {
        Coincident { a, b } => basic::coincident(v, *a, *b, out),
        PointOnCurve { point, curve } => curve::point_on_curve(v, *point, *curve, out),
        Horizontal { line } => {
            let (a, b) = v.line(*line)?;
            out.push(b.y - a.y);
            Ok(())
        }
        Vertical { line } => {
            let (a, b) = v.line(*line)?;
            out.push(b.x - a.x);
            Ok(())
        }
        HorizontalPoints { a, b } => {
            out.push(v.point(*b)?.y - v.point(*a)?.y);
            Ok(())
        }
        VerticalPoints { a, b } => {
            out.push(v.point(*b)?.x - v.point(*a)?.x);
            Ok(())
        }
        Parallel { a, b } => basic::parallel(v, *a, *b, out),
        Perpendicular { a, b } => basic::perpendicular(v, *a, *b, out),
        Tangent { a, b, internal } => curve::tangent(v, *a, *b, *internal, out),
        Equal { a, b } => basic::equal(v, *a, *b, out),
        Concentric { a, b } => {
            let d = v.center(*a)? - v.center(*b)?;
            out.extend([d.x, d.y]);
            Ok(())
        }
        Midpoint { point, line } => basic::midpoint(v, *point, *line, out),
        Symmetric { a, b, axis } => basic::symmetric(v, *a, *b, *axis, out),
        Collinear { a, b } => basic::collinear(v, *a, *b, out),
        Fix { entity, values } => basic::fix(v, *entity, values, out),
        Normal { line, curve } => curve::normal(v, *line, *curve, out),
        Distance { a, b } => dim::distance(v, *a, *b, value, out),
        HorizontalDistance { a, b } => dim::axis_distance(v, *a, *b, 0, value, out),
        VerticalDistance { a, b } => dim::axis_distance(v, *a, *b, 1, value, out),
        Length { line } => dim::length(v, *line, value, out),
        Radius { curve } => dim::radius(v, *curve, value, 1.0, out),
        Diameter { curve } => dim::radius(v, *curve, value, 2.0, out),
        Angle { a, b, supplementary } => dim::angle(v, *a, *b, *supplementary, value, out),
    }
}

/// Implicit equation of an arc: start and end at the same distance from the centre.
pub(crate) fn arc_radius(v: &View, arc: u64, out: &mut Vec<f64>) -> SketchResult<()> {
    if let crate::model::Geometry::Arc { center, start, end, .. } = v.geom(arc)? {
        let c = v.point(*center)?;
        out.push((v.point(*start)? - c).length() - (v.point(*end)? - c).length());
    }
    Ok(())
}
