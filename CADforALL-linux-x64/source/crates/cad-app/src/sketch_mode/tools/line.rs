//! Polyline tool: click-click chaining; each new segment starts with a point
//! coincident to the previous end. Esc / double-click / Enter ends the chain.

use super::{Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::scene::DecorRole;
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::infer::InferRequest;
use cad_sketch::{ConstraintKind, Sketch};

#[derive(Default)]
pub struct LineTool {
    /// End point of the chain so far (start of the next segment).
    anchor: Option<u64>,
    /// The anchor is a lone start point created by the first click.
    anchor_is_start: bool,
}

impl LineTool {
    fn end_chain(&mut self, cx: &mut ToolCx) -> bool {
        let Some(a) = self.anchor.take() else { return false };
        if self.anchor_is_start && cx.sk.users_of(a).is_empty() {
            cad_sketch::ops::delete_entity(cx.sk, a);
            cx.mark();
        }
        self.anchor_is_start = false;
        true
    }
}

impl Tool for LineTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Line
    }

    fn hint(&self) -> String {
        if self.anchor.is_some() { "Click the next point (Esc or double-click ends the chain)".into() } else { "Click the start point".into() }
    }

    fn inference(&self) -> Option<InferRequest> {
        Some(InferRequest { anchor: self.anchor, exclude: vec![] })
    }

    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        let Some(a) = self.anchor else {
            self.anchor = Some(cx.point_at(c));
            self.anchor_is_start = true;
            return;
        };
        let Some(apos) = cx.sk.point_pos(a) else {
            self.anchor = None;
            return;
        };
        if (c.pos - apos).length() <= c.tol * 0.5 {
            return; // zero-length segment
        }
        let start = if self.anchor_is_start {
            a
        } else {
            let s = cx.sk.add_point(apos);
            cx.sk.add_constraint(ConstraintKind::Coincident { a: s, b: a });
            s
        };
        let end = cx.sk.add_point(c.pos);
        let line = cx.sk.add_line_between(start, end);
        cx.flag(line);
        cx.snap(c, end, Some(line));
        cx.mark();
        // closing onto an existing endpoint ends the chain (like Onshape)
        let closed = c.snaps.iter().any(|s| s.kind == cad_sketch::infer::SnapKind::Endpoint);
        self.anchor = Some(end);
        self.anchor_is_start = false;
        if closed {
            self.anchor = None;
        }
    }

    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        if let Some(a) = self.anchor.and_then(|a| sk.point_pos(a)) {
            let role = if p.construction { DecorRole::PreviewConstruction } else { DecorRole::Preview };
            out.line(vec![a, c.pos], role, p.construction);
            let mid = (a + c.pos) * 0.5;
            out.label(mid, crate::sketch_mode::dim_value::format_dim(&ConstraintKind::Length { line: 0 }, (c.pos - a).length(), p.units));
        }
    }

    fn finish(&mut self, cx: &mut ToolCx) -> bool {
        self.end_chain(cx)
    }

    fn escape(&mut self, cx: &mut ToolCx) -> bool {
        self.end_chain(cx)
    }
}
