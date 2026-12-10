//! Arc tools: 3-point (start, end, through), tangent (from a curve end) and centre-point.

use super::{preview_by_clone, Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::scene::DecorRole;
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::infer::apply_snaps;
use cad_core::{cross2, DVec2};
use cad_sketch::infer::{Snap, SnapKind};
use cad_sketch::{ops, Geometry, Sketch};

/// (start, end) point ids of an arc.
fn arc_ends(sk: &Sketch, arc: u64) -> Option<(u64, u64, u64)> {
    match sk.geometry(arc)? {
        Geometry::Arc { center, start, end, .. } => Some((*center, *start, *end)),
        _ => None,
    }
}

/// Snaps to an arc end point: applied to whichever arc end lies at `pos`.
fn snap_end(cx: &mut ToolCx, arc: u64, pos: DVec2, snaps: &[Snap]) {
    let Some((_, s, e)) = arc_ends(cx.sk, arc) else { return };
    let near = |id: u64| cx.sk.point_pos(id).map_or(f64::MAX, |p| (p - pos).length());
    let p = if near(s) <= near(e) { s } else { e };
    apply_snaps(cx.sk, snaps, p, None);
}

#[derive(Default)]
pub struct Arc3Tool {
    pts: Vec<(DVec2, Vec<Snap>)>,
}

impl Tool for Arc3Tool {
    fn kind(&self) -> ToolKind {
        ToolKind::Arc3Point
    }
    fn hint(&self) -> String {
        ["Click the arc start", "Click the arc end", "Click a point the arc passes through"][self.pts.len().min(2)].into()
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
        match ops::arc_3pt(cx.sk, pts[0].0, c.pos, pts[1].0) {
            Ok(id) => {
                cx.flag(id);
                snap_end(cx, id, pts[0].0, &pts[0].1);
                snap_end(cx, id, pts[1].0, &pts[1].1);
                cx.mark();
            }
            Err(e) => cx.fail("Arc", e),
        }
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        match self.pts.as_slice() {
            [(a, _)] => out.line(vec![*a, c.pos], DecorRole::Preview, true),
            [(a, _), (b, _)] => preview_by_clone(sk, p.construction, p.pixel_size, out, |s| ops::arc_3pt(s, *a, c.pos, *b)),
            _ => {}
        }
    }
    fn escape(&mut self, _cx: &mut ToolCx) -> bool {
        !std::mem::take(&mut self.pts).is_empty()
    }
}

/// Tangent arc: start on the end point of a line/arc, then click the end.
#[derive(Default)]
pub struct TangentArcTool {
    from: Option<u64>,
}

impl TangentArcTool {
    /// End point of an open curve under the cursor (snap or hit).
    fn pick_end(sk: &Sketch, c: &Cursor) -> Option<u64> {
        let cand = c
            .snaps
            .iter()
            .find(|s| s.kind == SnapKind::Endpoint)
            .and_then(|s| s.targets.first().copied())
            .or(c.entity().filter(|e| sk.point_pos(*e).is_some()))?;
        (!sk.curves_at_point(cand).is_empty()).then_some(cand)
    }
}

impl Tool for TangentArcTool {
    fn kind(&self) -> ToolKind {
        ToolKind::TangentArc
    }
    fn hint(&self) -> String {
        if self.from.is_some() { "Click the arc end".into() } else { "Click the end point of a line or arc".into() }
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        let Some(from) = self.from else {
            self.from = Self::pick_end(cx.sk, c);
            if self.from.is_none() {
                cx.status = Some("Tangent arc must start at the end of a line or arc".into());
            }
            return;
        };
        match ops::tangent_arc(cx.sk, from, c.pos) {
            Ok(id) => {
                cx.flag(id);
                snap_end(cx, id, c.pos, &c.snaps);
                cx.mark();
                // chain: continue from the new arc's free end
                self.from = arc_ends(cx.sk, id).and_then(|(_, s, e)| {
                    [s, e].into_iter().find(|p| cx.sk.point_pos(*p).is_some_and(|q| (q - c.pos).length() < 1e-6))
                });
            }
            Err(e) => cx.fail("Tangent arc", e),
        }
    }
    fn inference(&self) -> Option<crate::sketch_mode::infer::InferRequest> {
        Some(crate::sketch_mode::infer::InferRequest { anchor: None, exclude: self.from.into_iter().collect() })
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        if let Some(from) = self.from {
            preview_by_clone(sk, p.construction, p.pixel_size, out, |s| ops::tangent_arc(s, from, c.pos));
        }
    }
    fn escape(&mut self, _cx: &mut ToolCx) -> bool {
        self.from.take().is_some()
    }
    fn picked(&self) -> Vec<u64> {
        self.from.into_iter().collect()
    }
}

/// Centre-point arc: centre, start (radius), end (direction follows the cursor).
#[derive(Default)]
pub struct CenterArcTool {
    pts: Vec<(DVec2, Vec<Snap>)>,
    /// Sweep direction decided from the cursor motion after the start click.
    ccw: Option<bool>,
}

impl Tool for CenterArcTool {
    fn kind(&self) -> ToolKind {
        ToolKind::CenterArc
    }
    fn hint(&self) -> String {
        ["Click the arc center", "Click the arc start", "Click the arc end"][self.pts.len().min(2)].into()
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        if self.pts.iter().any(|(p, _)| (*p - c.pos).length() <= c.tol * 0.5) {
            return;
        }
        if self.pts.len() < 2 {
            self.pts.push((c.pos, c.snaps.clone()));
            self.ccw = None;
            return;
        }
        let pts = std::mem::take(&mut self.pts);
        let ccw = self.ccw.take().unwrap_or_else(|| cross2(pts[1].0 - pts[0].0, c.pos - pts[0].0) >= 0.0);
        match ops::center_point_arc(cx.sk, pts[0].0, pts[1].0, c.pos, ccw) {
            Ok(id) => {
                cx.flag(id);
                if let Some((ctr, s, e)) = arc_ends(cx.sk, id) {
                    apply_snaps(cx.sk, &pts[0].1, ctr, None);
                    apply_snaps(cx.sk, &pts[1].1, s, None);
                    apply_snaps(cx.sk, &c.snaps, e, None);
                }
                cx.mark();
            }
            Err(e) => cx.fail("Arc", e),
        }
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        match self.pts.as_slice() {
            [(a, _)] => out.line(vec![*a, c.pos], DecorRole::Preview, true),
            [(a, _), (b, _)] => {
                let ccw = self.ccw.unwrap_or_else(|| cross2(*b - *a, c.pos - *a) >= 0.0);
                preview_by_clone(sk, p.construction, p.pixel_size, out, |s| ops::center_point_arc(s, *a, *b, c.pos, ccw));
            }
            _ => {}
        }
    }
    fn escape(&mut self, _cx: &mut ToolCx) -> bool {
        !std::mem::take(&mut self.pts).is_empty()
    }
}
