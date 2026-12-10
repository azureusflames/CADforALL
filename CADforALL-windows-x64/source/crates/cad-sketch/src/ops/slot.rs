//! Straight slot: two semicircular caps joined by tangent lines.

use crate::error::{SketchError, SketchResult};
use crate::model::{ConstraintKind, Sketch};
use cad_core::DVec2;

/// Ids created by [`slot`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotIds {
    /// Cap arcs around `c1` and `c2`.
    pub arcs: [u64; 2],
    /// Side lines (left side, right side relative to c1 -> c2).
    pub lines: [u64; 2],
    /// Construction centre line between the cap centres.
    pub center_line: u64,
}

/// Slot of total `width` whose cap centres are `c1` and `c2`.
pub fn slot(sk: &mut Sketch, c1: DVec2, c2: DVec2, width: f64) -> SketchResult<SlotIds> {
    let d = c2 - c1;
    if d.length() < 1e-12 || width <= 0.0 {
        return Err(SketchError::Degenerate("degenerate slot".into()));
    }
    let u = d.normalize();
    let n = DVec2::new(-u.y, u.x) * (width * 0.5);
    let (pc1, pc2) = (sk.add_point(c1), sk.add_point(c2));
    let a1 = sk.add_point(c1 + n);
    let b1 = sk.add_point(c2 + n);
    let b2 = sk.add_point(c2 - n);
    let a2 = sk.add_point(c1 - n);
    let arc2 = sk.add_arc_between(pc2, b2, b1, true);
    let arc1 = sk.add_arc_between(pc1, a1, a2, true);
    let top = sk.add_line_between(b1, a1);
    let bottom = sk.add_line_between(a2, b2);
    let center_line = sk.add_line_between(pc1, pc2);
    sk.set_construction(center_line, true);
    for (l, a) in [(top, arc1), (top, arc2), (bottom, arc1), (bottom, arc2)] {
        sk.add_constraint(ConstraintKind::Tangent { a: l, b: a, internal: false });
    }
    sk.add_constraint(ConstraintKind::Equal { a: arc1, b: arc2 });
    Ok(SlotIds { arcs: [arc1, arc2], lines: [top, bottom], center_line })
}
