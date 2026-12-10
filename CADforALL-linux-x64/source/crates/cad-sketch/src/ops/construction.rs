//! Construction geometry helpers.

use crate::model::Sketch;
use cad_core::DVec2;

/// Toggle the construction flag of entities (and the points of curves).
pub fn convert_to_construction(sk: &mut Sketch, ids: &[u64], construction: bool) {
    for id in ids {
        sk.set_construction(*id, construction);
    }
}

/// New construction line.
pub fn construction_line(sk: &mut Sketch, a: DVec2, b: DVec2) -> u64 {
    let l = sk.add_line(a, b);
    sk.set_construction(l, true);
    l
}
