//! Ellipse: centre, major-axis end, then a point fixing the minor radius.

use super::{preview_by_clone, Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::scene::DecorRole;
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::infer::apply_snaps;
use crate::sketch_mode::measure::line_dist;
use cad_core::DVec2;
use cad_sketch::infer::Snap;
use cad_sketch::{Geometry, Sketch};

#[derive(Default)]
pub struct EllipseTool {
    pts: Vec<(DVec2, Vec<Snap>)>,
}

fn minor(center: DVec2, major: DVec2, p: DVec2) -> f64 {
    line_dist(p, center, major).abs().min((major - center).length())
}

impl Tool for EllipseTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Ellipse
    }
    fn hint(&self) -> String {
        ["Click the ellipse center", "Click the end of the major axis", "Click to set the minor radius"][self.pts.len().min(2)].into()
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
        let r = minor(pts[0].0, pts[1].0, c.pos);
        if r <= c.tol * 0.25 {
            self.pts = pts;
            return;
        }
        let id = cx.sk.add_ellipse(pts[0].0, pts[1].0, r);
        cx.flag(id);
        if let Some(Geometry::Ellipse { center, major, .. }) = cx.sk.geometry(id).cloned() {
            apply_snaps(cx.sk, &pts[0].1, center, None);
            apply_snaps(cx.sk, &pts[1].1, major, None);
        }
        cx.mark();
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        match self.pts.as_slice() {
            [(a, _)] => out.line(vec![*a, c.pos], DecorRole::Preview, true),
            [(a, _), (b, _)] => {
                let r = minor(*a, *b, c.pos).max(p.pixel_size);
                preview_by_clone(sk, p.construction, p.pixel_size, out, |s| s.add_ellipse(*a, *b, r));
            }
            _ => {}
        }
    }
    fn escape(&mut self, _cx: &mut ToolCx) -> bool {
        !std::mem::take(&mut self.pts).is_empty()
    }
}
