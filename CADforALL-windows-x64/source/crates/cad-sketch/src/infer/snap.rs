//! Snap candidates and the constraints they imply.

use super::align::{alignment_snaps, anchor_snaps};
use crate::geom::{closest_point, intersect_curves};
use crate::model::{ConstraintKind, Geometry, Sketch};
use cad_core::DVec2;

/// What the cursor snapped to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SnapKind {
    Endpoint,
    Center,
    Midpoint,
    Intersection,
    OnCurve,
    /// New line from the anchor is horizontal / vertical.
    Horizontal,
    Vertical,
    /// New line from the anchor is perpendicular to / tangent to the curve ending at the anchor.
    Perpendicular,
    Tangent,
    /// Cursor aligned horizontally / vertically with an existing point.
    HorizontalAlign,
    VerticalAlign,
}

/// A snap candidate. `targets` are the existing entities involved.
#[derive(Clone, Debug, PartialEq)]
pub struct Snap {
    pub kind: SnapKind,
    pub position: DVec2,
    pub targets: Vec<u64>,
    pub distance: f64,
}

impl Snap {
    /// Constraints to auto-add for a new point `new_point` placed at this snap.
    /// Line-direction snaps need the id of the new curve (`new_curve`).
    pub fn constraints(&self, new_point: u64, new_curve: Option<u64>) -> Vec<ConstraintKind> {
        use ConstraintKind as K;
        let t = |i: usize| self.targets.get(i).copied().unwrap_or(0);
        match self.kind {
            SnapKind::Endpoint | SnapKind::Center => vec![K::Coincident { a: new_point, b: t(0) }],
            SnapKind::Midpoint => vec![K::Midpoint { point: new_point, line: t(0) }],
            SnapKind::OnCurve => vec![K::PointOnCurve { point: new_point, curve: t(0) }],
            SnapKind::Intersection => vec![
                K::PointOnCurve { point: new_point, curve: t(0) },
                K::PointOnCurve { point: new_point, curve: t(1) },
            ],
            SnapKind::HorizontalAlign => vec![K::HorizontalPoints { a: t(0), b: new_point }],
            SnapKind::VerticalAlign => vec![K::VerticalPoints { a: t(0), b: new_point }],
            SnapKind::Horizontal => new_curve.map(|l| K::Horizontal { line: l }).into_iter().collect(),
            SnapKind::Vertical => new_curve.map(|l| K::Vertical { line: l }).into_iter().collect(),
            SnapKind::Perpendicular => new_curve.map(|l| K::Perpendicular { a: l, b: t(0) }).into_iter().collect(),
            SnapKind::Tangent => new_curve.map(|l| K::Tangent { a: l, b: t(0), internal: false }).into_iter().collect(),
        }
    }
}

/// Inference settings.
#[derive(Clone, Debug, PartialEq)]
pub struct InferOptions {
    /// Snap radius in sketch units (mm); the UI converts pixels to mm.
    pub tolerance: f64,
    /// Start point of the curve being drawn (enables H/V/perpendicular/tangent snaps).
    pub anchor: Option<u64>,
    /// Entities to ignore (e.g. the geometry being drawn).
    pub exclude: Vec<u64>,
}

impl InferOptions {
    pub fn new(tolerance: f64) -> Self {
        InferOptions { tolerance, anchor: None, exclude: vec![] }
    }
}

/// All snap candidates near `cursor`, best first (by kind priority, then distance).
pub fn infer_snaps(sk: &Sketch, cursor: DVec2, opts: &InferOptions) -> Vec<Snap> {
    let tol = opts.tolerance;
    let mut out = Vec::new();
    let skip = |id: u64| opts.exclude.contains(&id) || Some(id) == opts.anchor;
    let mut push = |kind, position: DVec2, targets: Vec<u64>| {
        let distance = (position - cursor).length();
        if distance <= tol {
            out.push(Snap { kind, position, targets, distance });
        }
    };
    let centers: Vec<u64> = sk
        .entities
        .values()
        .filter_map(|e| match e.geom {
            Geometry::Circle { center, .. } | Geometry::Arc { center, .. } | Geometry::Ellipse { center, .. } => Some(center),
            _ => None,
        })
        .collect();
    for e in sk.entities.values().filter(|e| !skip(e.id)) {
        match &e.geom {
            Geometry::Point { pos } if !centers.contains(&e.id) => push(SnapKind::Endpoint, *pos, vec![e.id]),
            Geometry::Point { .. } => {}
            Geometry::Line { p1, p2 } => {
                if let (Some(a), Some(b)) = (sk.point_pos(*p1), sk.point_pos(*p2)) {
                    push(SnapKind::Midpoint, (a + b) * 0.5, vec![e.id]);
                }
            }
            Geometry::Circle { center, .. } | Geometry::Arc { center, .. } | Geometry::Ellipse { center, .. } => {
                if let Some(c) = sk.point_pos(*center) {
                    push(SnapKind::Center, c, vec![*center]);
                }
            }
            Geometry::Spline { .. } | Geometry::Text(_) => {}
        }
    }
    let curves: Vec<(u64, cad_geom::Curve2)> =
        sk.curve_ids().into_iter().filter(|id| !skip(*id)).filter_map(|id| sk.entity_curve(id).map(|c| (id, c))).collect();
    for (id, c) in &curves {
        push(SnapKind::OnCurve, closest_point(c, cursor).point, vec![*id]);
    }
    for i in 0..curves.len() {
        for j in (i + 1)..curves.len() {
            for h in intersect_curves(&curves[i].1, &curves[j].1, 1e-9 * sk.characteristic_size()) {
                push(SnapKind::Intersection, h.point, vec![curves[i].0, curves[j].0]);
            }
        }
    }
    out.extend(alignment_snaps(sk, cursor, opts));
    out.extend(anchor_snaps(sk, cursor, opts));
    out.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.distance.total_cmp(&b.distance)));
    out
}

/// The single best snap, if any.
pub fn best_snap(sk: &Sketch, cursor: DVec2, opts: &InferOptions) -> Option<Snap> {
    infer_snaps(sk, cursor, opts).into_iter().next()
}
