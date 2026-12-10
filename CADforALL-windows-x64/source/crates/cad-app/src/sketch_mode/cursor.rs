//! The cursor as tools see it: raw position, inferred (snapped) position,
//! the snaps that will become constraints, and the item under it.

use super::api::SketchHit;
use cad_core::DVec2;
use cad_sketch::infer::Snap;

#[derive(Clone, Debug, PartialEq)]
pub struct Cursor {
    /// Cursor on the plane.
    pub raw: DVec2,
    /// Position after inference (equals `raw` without snaps).
    pub pos: DVec2,
    /// Applied snaps (0–2: one position snap, or up to two alignments).
    pub snaps: Vec<Snap>,
    /// Sketch item under the cursor.
    pub hit: Option<SketchHit>,
    /// Unused external (projected) curve under the cursor.
    pub external: Option<u64>,
    /// Pick / snap tolerance in mm.
    pub tol: f64,
    /// Shift held (suppresses inference).
    pub shift: bool,
    pub ctrl: bool,
}

impl Cursor {
    /// A plain cursor at `p` (tests, programmatic use).
    pub fn at(p: DVec2) -> Cursor {
        Cursor { raw: p, pos: p, snaps: vec![], hit: None, external: None, tol: 1.0, shift: false, ctrl: false }
    }

    pub fn with_hit(mut self, h: SketchHit) -> Cursor {
        self.hit = Some(h);
        self
    }

    pub fn entity(&self) -> Option<u64> {
        self.hit.and_then(SketchHit::entity)
    }
}
