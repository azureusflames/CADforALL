//! Trim a curve at its intersections with other curves.

use super::delete::{delete_entity, delete_if_orphan};
use super::split::set_geom;
use crate::error::{SketchError, SketchResult};
use crate::geom::{closest_point, intersect_curves};
use crate::model::{ConstraintKind, Geometry, Sketch};
use cad_core::DVec2;

/// Cut location on the trimmed curve.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cut {
    pub t: f64,
    pub point: DVec2,
    pub cutter: u64,
}

pub(crate) fn tolerance(sk: &Sketch) -> f64 {
    1e-7 * sk.characteristic_size().max(10.0)
}

/// All intersections of `entity` with the other curves of the sketch.
pub(crate) fn cuts(sk: &Sketch, entity: u64) -> SketchResult<Vec<Cut>> {
    let curve = sk.entity_curve(entity).ok_or(SketchError::UnknownEntity(entity))?;
    let tol = tolerance(sk);
    let mut out = Vec::new();
    for other in sk.curve_ids() {
        if other == entity {
            continue;
        }
        let Some(oc) = sk.entity_curve(other) else { continue };
        for h in intersect_curves(&curve, &oc, tol) {
            out.push(Cut { t: h.ta, point: h.point, cutter: other });
        }
    }
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    let dedup_tol = tol * 10.0;
    let mut deduped: Vec<Cut> = Vec::with_capacity(out.len());
    for c in out {
        if deduped.last().is_some_and(|prev| (prev.point - c.point).length() <= dedup_tol) {
            continue;
        }
        deduped.push(c);
    }
    if curve.is_closed()
        && deduped.len() >= 2
        && (deduped[0].point - deduped[deduped.len() - 1].point).length() <= dedup_tol
    {
        deduped.pop();
    }
    Ok(deduped)
}

/// Constrain new point `q` to the cutting curve (coincident with its end point if it is one).
pub(crate) fn attach(sk: &mut Sketch, q: u64, cut: &Cut) {
    let tol = tolerance(sk) * 10.0;
    let end = sk.geometry(cut.cutter).and_then(|g| g.endpoints()).and_then(|(a, b)| {
        [a, b].into_iter().find(|p| sk.point_pos(*p).is_some_and(|pp| (pp - cut.point).length() <= tol))
    });
    match end {
        Some(p) => sk.add_constraint(ConstraintKind::Coincident { a: q, b: p }),
        None => sk.add_constraint(ConstraintKind::PointOnCurve { point: q, curve: cut.cutter }),
    };
}

/// Trim the piece of `entity` nearest to `pick` (between neighbouring intersections).
/// Returns the remaining entity ids (empty when the whole entity was deleted).
pub fn trim(sk: &mut Sketch, entity: u64, pick: DVec2) -> SketchResult<Vec<u64>> {
    let geom = sk.geometry(entity).cloned().ok_or(SketchError::UnknownEntity(entity))?;
    let curve = sk.entity_curve(entity).ok_or(SketchError::UnknownEntity(entity))?;
    let tp = closest_point(&curve, pick).t;
    let all = cuts(sk, entity)?;
    match geom {
        Geometry::Line { .. } | Geometry::Arc { .. } => {
            let inner: Vec<Cut> = all.into_iter().filter(|c| c.t > 1e-9 && c.t < 1.0 - 1e-9).collect();
            let lo = inner.iter().rev().find(|c| c.t < tp).copied();
            let hi = inner.iter().find(|c| c.t > tp).copied();
            trim_open(sk, entity, &geom, lo, hi)
        }
        Geometry::Circle { center, .. } => {
            if all.len() < 2 {
                return Err(SketchError::Unsupported("a circle needs two intersections to be trimmed".into()));
            }
            let lo = all.iter().rev().find(|c| c.t < tp).or(all.last()).copied().unwrap_or(all[0]);
            let hi = all.iter().find(|c| c.t > tp).or(all.first()).copied().unwrap_or(all[0]);
            let qh = sk.add_point(hi.point);
            let ql = sk.add_point(lo.point);
            set_geom(sk, entity, Geometry::Arc { center, start: qh, end: ql, ccw: true });
            sk.constraints.retain(|_, c| !matches!(c.kind, ConstraintKind::Fix { entity: e, .. } if e == entity));
            attach(sk, qh, &hi);
            attach(sk, ql, &lo);
            Ok(vec![entity])
        }
        _ => Err(SketchError::Unsupported(format!("trim of a {}", geom.name()))),
    }
}

fn trim_open(sk: &mut Sketch, entity: u64, geom: &Geometry, lo: Option<Cut>, hi: Option<Cut>) -> SketchResult<Vec<u64>> {
    let (s, e) = geom.endpoints().ok_or(SketchError::UnknownEntity(entity))?;
    match (lo, hi) {
        (None, None) => {
            delete_entity(sk, entity);
            Ok(vec![])
        }
        (None, Some(h)) => {
            replace_end(sk, entity, s, &h);
            Ok(vec![entity])
        }
        (Some(l), None) => {
            replace_end(sk, entity, e, &l);
            Ok(vec![entity])
        }
        (Some(l), Some(h)) => {
            let qh = sk.add_point(h.point);
            let mut g2 = geom.clone();
            g2.replace_point(s, qh);
            let second = sk.add_entity(g2);
            let construction = sk.entities[&entity].construction;
            sk.set_construction(second, construction);
            attach(sk, qh, &h);
            replace_end(sk, entity, e, &l);
            match geom {
                Geometry::Line { .. } => sk.add_constraint(ConstraintKind::Collinear { a: entity, b: second }),
                _ => sk.add_constraint(ConstraintKind::Equal { a: entity, b: second }),
            };
            Ok(vec![entity, second])
        }
    }
}

/// Replace end point `old` of `entity` by a new point at the cut.
fn replace_end(sk: &mut Sketch, entity: u64, old: u64, cut: &Cut) {
    sk.constraints.retain(|_, c| !matches!(c.kind, ConstraintKind::Fix { entity: e, .. } if e == entity));
    let q = sk.add_point(cut.point);
    if let Some(en) = sk.entities.get_mut(&entity) {
        en.geom.replace_point(old, q);
    }
    delete_if_orphan(sk, old);
    attach(sk, q, cut);
}
