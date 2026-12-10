//! Rectangles.

use crate::model::{ConstraintKind, Sketch};
use cad_core::DVec2;

/// Corner rectangle: 4 lines (bottom, right, top, left in CCW order for
/// `c1` = lower-left) sharing corner points, with horizontal/vertical constraints.
pub fn rectangle(sk: &mut Sketch, c1: DVec2, c2: DVec2) -> [u64; 4] {
    let p = [
        sk.add_point(c1),
        sk.add_point(DVec2::new(c2.x, c1.y)),
        sk.add_point(c2),
        sk.add_point(DVec2::new(c1.x, c2.y)),
    ];
    let l = [
        sk.add_line_between(p[0], p[1]),
        sk.add_line_between(p[1], p[2]),
        sk.add_line_between(p[2], p[3]),
        sk.add_line_between(p[3], p[0]),
    ];
    sk.add_constraint(ConstraintKind::Horizontal { line: l[0] });
    sk.add_constraint(ConstraintKind::Horizontal { line: l[2] });
    sk.add_constraint(ConstraintKind::Vertical { line: l[1] });
    sk.add_constraint(ConstraintKind::Vertical { line: l[3] });
    l
}

/// Centre rectangle: rectangle plus two construction diagonals and a centre
/// point at the midpoint of the first diagonal. Returns (lines, centre point).
pub fn center_rectangle(sk: &mut Sketch, center: DVec2, corner: DVec2) -> ([u64; 4], u64) {
    let l = rectangle(sk, 2.0 * center - corner, corner);
    let pts: Vec<u64> = l.iter().filter_map(|id| sk.geometry(*id).and_then(|g| g.endpoints()).map(|e| e.0)).collect();
    let d1 = sk.add_line_between(pts[0], pts[2]);
    let d2 = sk.add_line_between(pts[1], pts[3]);
    sk.set_construction(d1, true);
    sk.set_construction(d2, true);
    let c = sk.add_point(center);
    sk.add_constraint(ConstraintKind::Midpoint { point: c, line: d1 });
    (l, c)
}
