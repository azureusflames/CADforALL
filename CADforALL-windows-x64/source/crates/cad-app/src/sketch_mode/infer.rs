//! Inference: choose the snaps for the cursor and turn them into constraints
//! when a point is placed.

use super::cursor::Cursor;
use super::external::{External, TempRef};
use cad_core::DVec2;
use cad_sketch::infer::{infer_snaps, InferOptions, Snap, SnapKind};
use cad_sketch::{ConstraintKind, Sketch};
use std::collections::BTreeMap;

/// What the active tool wants from inference.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InferRequest {
    /// Start point of the curve being drawn.
    pub anchor: Option<u64>,
    /// Entities to ignore.
    pub exclude: Vec<u64>,
}

fn is_position(k: SnapKind) -> bool {
    matches!(k, SnapKind::Endpoint | SnapKind::Center | SnapKind::Midpoint | SnapKind::Intersection | SnapKind::OnCurve)
}

/// Axis of an alignment/direction snap: 0 = fixes y (horizontal), 1 = fixes x (vertical), 2 = other.
fn axis(k: SnapKind) -> u8 {
    match k {
        SnapKind::Horizontal | SnapKind::HorizontalAlign => 0,
        SnapKind::Vertical | SnapKind::VerticalAlign => 1,
        _ => 2,
    }
}

/// Pick the snaps to apply from all candidates (best first): the best position
/// snap wins outright; otherwise combine one horizontal-type and one
/// vertical-type alignment (their intersection), or take the best direction snap.
pub fn choose(cands: &[Snap]) -> Vec<Snap> {
    let Some(first) = cands.first() else { return vec![] };
    if is_position(first.kind) {
        return vec![first.clone()];
    }
    let mut out = vec![first.clone()];
    let a0 = axis(first.kind);
    if a0 < 2
        && let Some(second) = cands.iter().find(|s| !is_position(s.kind) && axis(s.kind) < 2 && axis(s.kind) != a0)
    {
        out.push(second.clone());
    }
    out
}

/// Combined position of the chosen snaps.
pub fn snapped_position(raw: DVec2, snaps: &[Snap]) -> DVec2 {
    match snaps {
        [] => raw,
        [s] => s.position,
        [a, b, ..] => {
            let (h, v) = if axis(a.kind) == 0 { (a, b) } else { (b, a) };
            DVec2::new(v.position.x, h.position.y)
        }
    }
}

/// Run inference for the cursor; returns snaps with ids of the inference sketch
/// (temporary ids for external geometry, see [`External::inference_sketch`]).
pub fn infer(sk: &Sketch, ext: &External, raw: DVec2, tol: f64, req: &InferRequest) -> (Vec<Snap>, BTreeMap<u64, TempRef>) {
    let (tmp, map) = ext.inference_sketch(sk);
    let opts = InferOptions { tolerance: tol, anchor: req.anchor, exclude: req.exclude.clone() };
    let cands = infer_snaps(&tmp, raw, &opts);
    (choose(&cands), map)
}

/// Replace temporary external ids in the cursor's snaps by real entity ids.
pub fn resolve_cursor(sk: &mut Sketch, ext: &mut External, map: &BTreeMap<u64, TempRef>, c: &mut Cursor) {
    if map.is_empty() {
        return;
    }
    for s in &mut c.snaps {
        for t in &mut s.targets {
            *t = ext.resolve(sk, map, *t);
        }
    }
}

/// Add the constraints implied by `snaps` for a new point (and the new curve it
/// starts/ends, for direction snaps). Returns the constraint ids.
pub fn apply_snaps(sk: &mut Sketch, snaps: &[Snap], point: u64, curve: Option<u64>) -> Vec<u64> {
    let mut out = Vec::new();
    for s in snaps {
        for k in s.constraints(point, curve) {
            if degenerate(sk, &k) {
                continue;
            }
            out.push(match k {
                ConstraintKind::Tangent { a, b, .. } => sk.add_tangent(a, b),
                k => sk.add_constraint(k),
            });
        }
    }
    out
}

fn degenerate(sk: &Sketch, k: &ConstraintKind) -> bool {
    let r = k.refs();
    r.contains(&0) || r.iter().any(|id| !sk.entities.contains_key(id)) || (r.len() == 2 && r[0] == r[1])
}

/// Snap kind → overlay glyph kind.
pub fn glyph_kind(k: SnapKind) -> crate::scene::SnapGlyphKind {
    use crate::scene::SnapGlyphKind as G;
    match k {
        SnapKind::Endpoint => G::Endpoint,
        SnapKind::Center => G::Center,
        SnapKind::Midpoint => G::Midpoint,
        SnapKind::Intersection => G::Intersection,
        SnapKind::OnCurve => G::OnCurve,
        SnapKind::Horizontal | SnapKind::HorizontalAlign => G::Horizontal,
        SnapKind::Vertical | SnapKind::VerticalAlign => G::Vertical,
        SnapKind::Perpendicular => G::Perpendicular,
        SnapKind::Tangent => G::Tangent,
    }
}
