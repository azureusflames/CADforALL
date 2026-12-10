//! Conversion of sketch entity geometry to [`Curve2`].

use super::spline::{control_point_spline, interpolating_spline};
use crate::model::{Geometry, SplineKind};
use cad_core::DVec2;
use cad_geom::Curve2;
use std::f64::consts::TAU;

/// Build the curve of `g` using `point` to resolve point ids; `scalar` is the
/// circle radius / ellipse minor radius. Returns None for points, texts (many
/// curves: see `Sketch::entity_curves`) or missing refs.
pub fn build_curve2(g: &Geometry, point: &dyn Fn(u64) -> Option<DVec2>, scalar: f64) -> Option<Curve2> {
    Some(match g {
        Geometry::Point { .. } | Geometry::Text(_) => return None,
        Geometry::Line { p1, p2 } => Curve2::Line { a: point(*p1)?, b: point(*p2)? },
        Geometry::Circle { center, .. } => Curve2::Circle { center: point(*center)?, radius: scalar },
        Geometry::Arc { center, start, end, ccw } => arc_from_points(point(*center)?, point(*start)?, point(*end)?, *ccw),
        Geometry::Ellipse { center, major, .. } => {
            let c = point(*center)?;
            let m = point(*major)? - c;
            let len = m.length().max(1e-300);
            Curve2::Ellipse { center: c, major: m, ratio: scalar / len, start_angle: 0.0, end_angle: TAU }
        }
        Geometry::Spline { points, kind, degree } => {
            let pts: Option<Vec<DVec2>> = points.iter().map(|p| point(*p)).collect();
            let pts = pts?;
            if pts.len() < 2 {
                return None;
            }
            match kind {
                SplineKind::Interpolating => interpolating_spline(&pts, *degree),
                SplineKind::ControlPoints => control_point_spline(&pts, *degree),
            }
        }
    })
}

/// Arc through centre / start / end points.
pub fn arc_from_points(c: DVec2, s: DVec2, e: DVec2, ccw: bool) -> Curve2 {
    let ds = s - c;
    let de = e - c;
    Curve2::Arc {
        center: c,
        radius: ds.length(),
        start_angle: ds.y.atan2(ds.x),
        end_angle: de.y.atan2(de.x),
        ccw,
    }
}
