//! Extend a line or arc end to the nearest curve.

use super::trim::{attach, tolerance, Cut};
use crate::error::{SketchError, SketchResult};
use crate::geom::circle::angle_of;
use crate::geom::intersect_curves;
use crate::model::{ConstraintKind, Geometry, Sketch};
use cad_core::DVec2;
use cad_geom::Curve2;

/// Extend the end of `entity` nearest to `pick` until it meets another curve.
/// Returns the id of the (possibly new) end point.
pub fn extend(sk: &mut Sketch, entity: u64, pick: DVec2) -> SketchResult<u64> {
    let geom = sk.geometry(entity).cloned().ok_or(SketchError::UnknownEntity(entity))?;
    let (s, e) = geom.endpoints().ok_or_else(|| SketchError::Unsupported(format!("extend of a {}", geom.name())))?;
    let pos = |p: u64| sk.point_pos(p).ok_or(SketchError::UnknownEntity(p));
    let (ps, pe) = (pos(s)?, pos(e)?);
    let at_end = (pick - pe).length() <= (pick - ps).length();
    let (end, endpos) = if at_end { (e, pe) } else { (s, ps) };
    let path = match &geom {
        Geometry::Line { .. } => {
            let other = if at_end { ps } else { pe };
            let d = (endpos - other).normalize_or_zero();
            Curve2::Line { a: endpos, b: endpos + d * sk.characteristic_size() * 1e3 }
        }
        Geometry::Arc { center, ccw, .. } => {
            let c = pos(*center)?;
            let r = (ps - c).length();
            let (a_s, a_e) = (angle_of(c, ps), angle_of(c, pe));
            if at_end {
                Curve2::Arc { center: c, radius: r, start_angle: a_e, end_angle: a_s, ccw: *ccw }
            } else {
                Curve2::Arc { center: c, radius: r, start_angle: a_s, end_angle: a_e, ccw: !*ccw }
            }
        }
        _ => return Err(SketchError::Unsupported(format!("extend of a {}", geom.name()))),
    };
    let tol = tolerance(sk);
    let mut best: Option<Cut> = None;
    for other in sk.curve_ids() {
        if other == entity {
            continue;
        }
        let Some(oc) = sk.entity_curve(other) else { continue };
        for h in intersect_curves(&path, &oc, tol) {
            if (h.point - endpos).length() > tol * 10.0 && best.is_none_or(|b| h.ta < b.t) {
                best = Some(Cut { t: h.ta, point: h.point, cutter: other });
            }
        }
    }
    let cut = best.ok_or(SketchError::NoIntersection)?;
    let q = if sk.users_of(end).len() > 1 {
        let q = sk.add_point(cut.point);
        if let Some(en) = sk.entities.get_mut(&entity) {
            en.geom.replace_point(end, q);
        }
        q
    } else {
        sk.set_point_pos(end, cut.point);
        end
    };
    sk.constraints.retain(|_, c| !matches!(c.kind, ConstraintKind::Fix { entity: id, .. } if id == entity || id == q));
    attach(sk, q, &cut);
    Ok(q)
}
