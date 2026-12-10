//! Constraint glyph placement: small icons next to the constrained entities,
//! stacked along each entity so they do not overlap.

use crate::icons::Icon;
use crate::sketch_mode::describe::kind_icon;
use cad_core::DVec2;
use cad_sketch::geom::tangent_at;
use cad_sketch::{ConstraintKind as K, Geometry, Sketch};
use std::collections::HashMap;

const OFFSET_PX: f64 = 14.0;
const STEP_PX: f64 = 18.0;
/// Hit radius of a glyph in pixels.
pub const GLYPH_PICK_PX: f64 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphPos {
    pub constraint: u64,
    pub pos: DVec2,
    pub icon: Icon,
}

/// Entities a glyph of this constraint is drawn next to.
fn hosts(sk: &Sketch, k: &K) -> Vec<u64> {
    match k {
        K::Midpoint { point, .. } | K::PointOnCurve { point, .. } => vec![*point],
        K::Symmetric { a, b, .. } => vec![*a, *b],
        K::Coincident { a, .. } => vec![*a],
        K::Normal { line, .. } => vec![*line],
        _ => {
            let r = k.refs();
            let curves: Vec<u64> = r.iter().copied().filter(|id| sk.geometry(*id).is_some_and(|g| !g.is_point())).collect();
            if curves.is_empty() { r.into_iter().take(1).collect() } else { curves }
        }
    }
}

/// (base position, stacking direction) for glyphs on entity `id`.
fn base(sk: &Sketch, id: u64, px: f64) -> Option<(DVec2, DVec2)> {
    let off = OFFSET_PX * px;
    match sk.geometry(id)? {
        Geometry::Point { pos } => Some((*pos + DVec2::new(off, off), DVec2::X)),
        Geometry::Circle { .. } => {
            let (c, r) = sk.circle_of(id)?;
            Some((c + DVec2::new(0.0, r + off), DVec2::X))
        }
        _ => {
            let c = sk.entity_curve(id)?;
            let t = tangent_at(&c, 0.5).normalize_or(DVec2::X);
            let n = DVec2::new(-t.y, t.x);
            Some((c.point_at(0.5) + n * off, t))
        }
    }
}

/// Glyphs of all geometric (non-dimensional) constraints.
pub fn layout(sk: &Sketch, px: f64, show_coincident: bool) -> Vec<GlyphPos> {
    let mut slots: HashMap<u64, usize> = HashMap::new();
    let mut out = vec![];
    for c in sk.constraints.values() {
        if c.kind.is_dimensional() || (!show_coincident && matches!(c.kind, K::Coincident { .. })) {
            continue;
        }
        let icon = kind_icon(&c.kind);
        for h in hosts(sk, &c.kind) {
            let Some((b, dir)) = base(sk, h, px) else { continue };
            let k = slots.entry(h).or_insert(0);
            // alternate around the base: 0, +1, -1, +2, ...
            let step = if k.is_multiple_of(2) { (*k / 2) as f64 } else { -(k.div_ceil(2) as f64) };
            *k += 1;
            out.push(GlyphPos { constraint: c.id, pos: b + dir * step * STEP_PX * px, icon });
        }
    }
    out
}
