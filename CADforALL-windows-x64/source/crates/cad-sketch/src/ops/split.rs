//! Split a line or arc at a point.

use crate::error::{SketchError, SketchResult};
use crate::geom::closest_point;
use crate::model::{ConstraintKind, Geometry, Sketch};
use cad_core::DVec2;

/// Split `entity` at the point of the curve closest to `at`. Returns
/// `[original (first part), new (second part)]`; the new point is shared.
pub fn split_at(sk: &mut Sketch, entity: u64, at: DVec2) -> SketchResult<[u64; 2]> {
    let curve = sk.entity_curve(entity).ok_or(SketchError::UnknownEntity(entity))?;
    let cp = closest_point(&curve, at);
    if cp.t <= 1e-9 || cp.t >= 1.0 - 1e-9 {
        return Err(SketchError::Degenerate("split point at an end of the curve".into()));
    }
    let geom = sk.geometry(entity).cloned().ok_or(SketchError::UnknownEntity(entity))?;
    let m = sk.add_point(cp.point);
    let construction = sk.entities[&entity].construction;
    let new = match geom {
        Geometry::Line { p1, p2 } => {
            set_geom(sk, entity, Geometry::Line { p1, p2: m });
            let n = sk.add_line_between(m, p2);
            sk.add_constraint(ConstraintKind::Collinear { a: entity, b: n });
            n
        }
        Geometry::Arc { center, start, end, ccw } => {
            set_geom(sk, entity, Geometry::Arc { center, start, end: m, ccw });
            sk.add_arc_between(center, m, end, ccw)
        }
        _ => {
            sk.entities.remove(&m);
            return Err(SketchError::Unsupported(format!("split of a {}", geom.name())));
        }
    };
    sk.constraints.retain(|_, c| !matches!(c.kind, ConstraintKind::Fix { entity: e, .. } if e == entity));
    sk.set_construction(new, construction);
    Ok([entity, new])
}

/// Replace the geometry of an entity.
pub(crate) fn set_geom(sk: &mut Sketch, id: u64, g: Geometry) {
    if let Some(e) = sk.entities.get_mut(&id) {
        e.geom = g;
    }
}
