//! Interpolating spline through clicked points; double-click or Enter ends it.

use super::{preview_by_clone, Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::scene::DecorRole;
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::infer::apply_snaps;
use cad_core::DVec2;
use cad_sketch::infer::Snap;
use cad_sketch::{Geometry, Sketch, SplineKind};

#[derive(Default)]
pub struct SplineTool {
    pts: Vec<(DVec2, Vec<Snap>)>,
}

fn degree(n: usize) -> usize {
    (n.saturating_sub(1)).clamp(1, 3)
}

impl SplineTool {
    fn create(&mut self, cx: &mut ToolCx) -> bool {
        let pts = std::mem::take(&mut self.pts);
        if pts.len() < 2 {
            return !pts.is_empty();
        }
        let xy: Vec<DVec2> = pts.iter().map(|p| p.0).collect();
        let id = cx.sk.add_spline(&xy, SplineKind::Interpolating, degree(xy.len()));
        cx.flag(id);
        if let Some(Geometry::Spline { points, .. }) = cx.sk.geometry(id).cloned() {
            for (pid, (_, snaps)) in points.iter().zip(&pts) {
                apply_snaps(cx.sk, snaps, *pid, None);
            }
        }
        cx.mark();
        true
    }
}

impl Tool for SplineTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Spline
    }
    fn hint(&self) -> String {
        if self.pts.is_empty() { "Click the first spline point".into() } else { "Click more points; double-click or Enter to finish".into() }
    }
    fn click(&mut self, _cx: &mut ToolCx, c: &Cursor) {
        if self.pts.last().is_some_and(|(p, _)| (*p - c.pos).length() <= c.tol * 0.5) {
            return;
        }
        self.pts.push((c.pos, c.snaps.clone()));
    }
    fn double_click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        self.click(cx, c);
        self.create(cx);
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        let mut xy: Vec<DVec2> = self.pts.iter().map(|p| p.0).collect();
        if xy.is_empty() {
            return;
        }
        xy.push(c.pos);
        if xy.len() == 2 {
            out.line(xy, DecorRole::Preview, false);
        } else {
            preview_by_clone(sk, p.construction, p.pixel_size, out, |s| s.add_spline(&xy, SplineKind::Interpolating, degree(xy.len())));
        }
    }
    fn finish(&mut self, cx: &mut ToolCx) -> bool {
        self.create(cx)
    }
    fn escape(&mut self, cx: &mut ToolCx) -> bool {
        // Esc keeps a spline with enough points, like Enter
        self.create(cx)
    }
}
