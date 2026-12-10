//! Tool previews: lines/labels drawn by the overlay, usually produced by
//! running the real operation on a scratch copy of the sketch.

use crate::scene::{DecorLabel, DecorLine, DecorRole};
use cad_core::DVec2;
use cad_sketch::Sketch;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preview {
    pub lines: Vec<DecorLine>,
    pub labels: Vec<DecorLabel>,
    /// Existing entities to emphasise (e.g. the piece trim would remove).
    pub emphasize: Vec<u64>,
    /// External (projected) curve to highlight.
    pub external: Option<u64>,
}

impl Preview {
    pub fn line(&mut self, pts: Vec<DVec2>, role: DecorRole, dashed: bool) {
        if pts.len() >= 2 {
            self.lines.push(DecorLine { points: pts, role, dashed });
        }
    }

    pub fn label(&mut self, pos: DVec2, text: String) {
        self.labels.push(DecorLabel { pos, text });
    }

    /// Add every curve of `sk` with id >= `first` as preview geometry.
    pub fn new_curves(&mut self, sk: &Sketch, first: u64, tol: f64) {
        for e in sk.entities.range(first..).map(|(_, e)| e).filter(|e| !e.geom.is_point()) {
            for c in sk.entity_curves(e.id) {
                let role = if e.construction { DecorRole::PreviewConstruction } else { DecorRole::Preview };
                self.line(c.tessellate(tol), role, e.construction);
            }
        }
    }
}

/// Run `f` on a copy of `sk` and preview the curves it creates. Construction
/// mode is applied to the created curves when `construction` is set.
pub fn preview_by_clone<R>(sk: &Sketch, construction: bool, tol: f64, out: &mut Preview, f: impl FnOnce(&mut Sketch) -> R) {
    let mut tmp = sk.clone();
    let first = tmp.next_id;
    f(&mut tmp);
    if construction {
        let ids: Vec<u64> = tmp.entities.range(first..).map(|(id, _)| *id).collect();
        cad_sketch::ops::convert_to_construction(&mut tmp, &ids, true);
    }
    out.new_curves(&tmp, first, tol);
}
