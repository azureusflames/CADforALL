//! Alignment snaps (H/V with existing points) and anchor-relative direction snaps.

use super::snap::{InferOptions, Snap, SnapKind};
use crate::geom::tangent_at;
use crate::model::{Geometry, Sketch};
use cad_core::DVec2;

/// Horizontal / vertical alignment with existing points (nearest of each kind).
pub(crate) fn alignment_snaps(sk: &Sketch, cursor: DVec2, opts: &InferOptions) -> Vec<Snap> {
    let tol = opts.tolerance;
    let mut best_h: Option<Snap> = None;
    let mut best_v: Option<Snap> = None;
    for e in sk.entities.values() {
        let Geometry::Point { pos } = e.geom else { continue };
        if opts.exclude.contains(&e.id) || (pos - cursor).length() <= tol {
            continue;
        }
        let dy = (cursor.y - pos.y).abs();
        if dy <= tol && best_h.as_ref().is_none_or(|b| dy < b.distance) {
            best_h = Some(Snap { kind: SnapKind::HorizontalAlign, position: DVec2::new(cursor.x, pos.y), targets: vec![e.id], distance: dy });
        }
        let dx = (cursor.x - pos.x).abs();
        if dx <= tol && best_v.as_ref().is_none_or(|b| dx < b.distance) {
            best_v = Some(Snap { kind: SnapKind::VerticalAlign, position: DVec2::new(pos.x, cursor.y), targets: vec![e.id], distance: dx });
        }
    }
    best_h.into_iter().chain(best_v).collect()
}

/// Snaps for a line being drawn from `opts.anchor`.
pub(crate) fn anchor_snaps(sk: &Sketch, cursor: DVec2, opts: &InferOptions) -> Vec<Snap> {
    let Some(anchor) = opts.anchor else { return vec![] };
    let Some(a) = sk.point_pos(anchor) else { return vec![] };
    let tol = opts.tolerance;
    let mut out = Vec::new();
    let mut along = |kind: SnapKind, dir: DVec2, target: Vec<u64>| {
        let d = dir.normalize_or_zero();
        if d == DVec2::ZERO {
            return;
        }
        let s = (cursor - a).dot(d);
        if s <= tol {
            return;
        }
        let p = a + d * s;
        let dist = (p - cursor).length();
        if dist <= tol {
            out.push(Snap { kind, position: p, targets: target, distance: dist });
        }
    };
    let sx = if cursor.x >= a.x { 1.0 } else { -1.0 };
    let sy = if cursor.y >= a.y { 1.0 } else { -1.0 };
    along(SnapKind::Horizontal, DVec2::new(sx, 0.0), vec![]);
    along(SnapKind::Vertical, DVec2::new(0.0, sy), vec![]);
    for (curve, _) in sk.curves_at_point(anchor) {
        if opts.exclude.contains(&curve) {
            continue;
        }
        let Some(cv) = sk.entity_curve(curve) else { continue };
        let at_end = (cv.end() - a).length() <= (cv.start() - a).length();
        let t = if at_end { tangent_at(&cv, 1.0) } else { -tangent_at(&cv, 0.0) };
        let n = DVec2::new(-t.y, t.x);
        match sk.geometry(curve) {
            Some(Geometry::Line { .. }) => {
                along(SnapKind::Perpendicular, n, vec![curve]);
                along(SnapKind::Perpendicular, -n, vec![curve]);
            }
            Some(Geometry::Arc { .. }) => along(SnapKind::Tangent, t, vec![curve]),
            _ => {}
        }
    }
    out
}
