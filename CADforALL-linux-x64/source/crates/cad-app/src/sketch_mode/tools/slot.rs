//! Straight slot: two cap centres, then the width.

use super::{preview_by_clone, Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::scene::DecorRole;
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::infer::apply_snaps;
use crate::sketch_mode::measure::line_dist;
use cad_core::DVec2;
use cad_sketch::infer::Snap;
use cad_sketch::{ops, Geometry, Sketch};

#[derive(Default)]
pub struct SlotTool {
    pts: Vec<(DVec2, Vec<Snap>)>,
}

fn width(a: DVec2, b: DVec2, p: DVec2) -> f64 {
    line_dist(p, a, b).abs() * 2.0
}

impl Tool for SlotTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Slot
    }
    fn hint(&self) -> String {
        ["Click the first cap center", "Click the second cap center", "Click to set the slot width"][self.pts.len().min(2)].into()
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        if self.pts.iter().any(|(p, _)| (*p - c.pos).length() <= c.tol * 0.5) {
            return;
        }
        if self.pts.len() < 2 {
            self.pts.push((c.pos, c.snaps.clone()));
            return;
        }
        let pts = std::mem::take(&mut self.pts);
        let w = width(pts[0].0, pts[1].0, c.pos);
        if w <= c.tol * 0.5 {
            self.pts = pts;
            return;
        }
        match ops::slot(cx.sk, pts[0].0, pts[1].0, w) {
            Ok(ids) => {
                cx.flag_all(&[ids.arcs[0], ids.arcs[1], ids.lines[0], ids.lines[1]]);
                for (arc, snaps) in ids.arcs.iter().zip([&pts[0].1, &pts[1].1]) {
                    if let Some(Geometry::Arc { center, .. }) = cx.sk.geometry(*arc).cloned() {
                        apply_snaps(cx.sk, snaps, center, None);
                    }
                }
                cx.mark();
            }
            Err(e) => cx.fail("Slot", e),
        }
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        match self.pts.as_slice() {
            [(a, _)] => out.line(vec![*a, c.pos], DecorRole::Preview, true),
            [(a, _), (b, _)] => {
                let w = width(*a, *b, c.pos).max(p.pixel_size);
                preview_by_clone(sk, p.construction, p.pixel_size, out, |s| ops::slot(s, *a, *b, w));
            }
            _ => {}
        }
    }
    fn escape(&mut self, _cx: &mut ToolCx) -> bool {
        !std::mem::take(&mut self.pts).is_empty()
    }
}
