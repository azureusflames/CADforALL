//! Click-on-curve modifiers: trim (remove the piece under the cursor),
//! extend (to the next curve) and split (at the cursor).

use super::{Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::scene::DecorRole;
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::infer::InferRequest;
use cad_core::DVec2;
use cad_sketch::geom::closest_point;
use cad_sketch::{ops, Sketch};

pub struct ModifyTool {
    kind: ToolKind,
}

impl ModifyTool {
    pub fn new(kind: ToolKind) -> Self {
        ModifyTool { kind }
    }

    fn target(sk: &Sketch, c: &Cursor) -> Option<u64> {
        c.entity().filter(|e| sk.geometry(*e).is_some_and(|g| !g.is_point()) && !sk.entities[e].external)
    }

    fn apply(&self, sk: &mut Sketch, e: u64, at: DVec2) -> Result<(), cad_sketch::SketchError> {
        match self.kind {
            ToolKind::Trim => ops::trim(sk, e, at).map(|_| ()),
            ToolKind::Extend => ops::extend(sk, e, at).map(|_| ()),
            _ => ops::split_at(sk, e, at).map(|_| ()),
        }
    }
}

/// Polyline runs of `curve` (sampled) that are farther than `tol` from every
/// curve of `after` — i.e. what an operation removed.
fn removed_runs(before: &Sketch, after: &Sketch, curve: u64, tol: f64) -> Vec<Vec<DVec2>> {
    let Some(c) = before.entity_curve(curve) else { return vec![] };
    let others: Vec<_> = after.curve_ids().into_iter().filter_map(|id| after.entity_curve(id)).collect();
    let mut runs = vec![];
    let mut cur: Vec<DVec2> = vec![];
    for i in 0..=96 {
        let p = c.point_at(i as f64 / 96.0);
        if others.iter().all(|o| closest_point(o, p).distance > tol) {
            cur.push(p);
        } else if !cur.is_empty() {
            runs.push(std::mem::take(&mut cur));
        }
    }
    runs.push(cur);
    runs.into_iter().filter(|r| r.len() >= 2).collect()
}

impl Tool for ModifyTool {
    fn kind(&self) -> ToolKind {
        self.kind
    }
    fn hint(&self) -> String {
        match self.kind {
            ToolKind::Trim => "Click the pieces to remove".into(),
            ToolKind::Extend => "Click near the end of a curve to extend it".into(),
            _ => "Click a curve where it should be split".into(),
        }
    }
    fn inference(&self) -> Option<InferRequest> {
        None
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        let Some(e) = Self::target(cx.sk, c) else { return };
        match self.apply(cx.sk, e, c.raw) {
            Ok(()) => cx.mark(),
            Err(err) => cx.fail(self.kind.label(), err),
        }
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        let Some(e) = Self::target(sk, c) else { return };
        let mut tmp = sk.clone();
        if self.apply(&mut tmp, e, c.raw).is_err() {
            return;
        }
        match self.kind {
            ToolKind::Trim => {
                for run in removed_runs(sk, &tmp, e, p.pixel_size * 1.5) {
                    out.line(run, DecorRole::Warning, false);
                }
            }
            ToolKind::Extend => {
                let first = sk.next_id;
                out.new_curves(&tmp, first, p.pixel_size);
                if let Some(cv) = tmp.entity_curve(e) {
                    out.line(cv.tessellate(p.pixel_size), DecorRole::Preview, false);
                }
            }
            _ => {
                if let Some(cv) = sk.entity_curve(e) {
                    let q = closest_point(&cv, c.raw).point;
                    out.line(vec![q - DVec2::splat(p.pixel_size * 4.0), q + DVec2::splat(p.pixel_size * 4.0)], DecorRole::Warning, false);
                }
            }
        }
    }
}
