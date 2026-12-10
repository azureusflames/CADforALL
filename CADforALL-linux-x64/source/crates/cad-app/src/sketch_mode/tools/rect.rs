//! Corner and centre rectangles.

use super::{preview_by_clone, Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::sketch_mode::cursor::Cursor;
use cad_core::DVec2;
use cad_sketch::infer::Snap;
use cad_sketch::{ops, Sketch};

pub struct RectTool {
    center: bool,
    first: Option<(DVec2, Vec<Snap>)>,
}

impl RectTool {
    pub fn new(center: bool) -> Self {
        RectTool { center, first: None }
    }
}

/// Corner point of `lines` nearest to `p`.
fn corner_near(sk: &Sketch, lines: &[u64], p: DVec2) -> Option<u64> {
    lines
        .iter()
        .filter_map(|l| sk.geometry(*l).and_then(|g| g.endpoints()))
        .flat_map(|(a, b)| [a, b])
        .filter_map(|id| sk.point_pos(id).map(|q| (id, (q - p).length())))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|x| x.0)
}

impl Tool for RectTool {
    fn kind(&self) -> ToolKind {
        if self.center { ToolKind::CenterRectangle } else { ToolKind::Rectangle }
    }

    fn hint(&self) -> String {
        match (self.first.is_some(), self.center) {
            (false, false) => "Click the first corner".into(),
            (false, true) => "Click the center".into(),
            (true, _) => "Click the opposite corner".into(),
        }
    }

    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        let Some((p0, snaps0)) = self.first.take() else {
            self.first = Some((c.pos, c.snaps.clone()));
            return;
        };
        let d = c.pos - p0;
        if d.x.abs() <= c.tol * 0.5 || d.y.abs() <= c.tol * 0.5 {
            self.first = Some((p0, snaps0));
            return;
        }
        let (lines, first_pt) = if self.center {
            let (l, centre) = ops::center_rectangle(cx.sk, p0, c.pos);
            (l, Some(centre))
        } else {
            let l = ops::rectangle(cx.sk, p0, c.pos);
            (l, corner_near(cx.sk, &l, p0))
        };
        cx.flag_all(&lines);
        if let Some(p) = first_pt {
            crate::sketch_mode::infer::apply_snaps(cx.sk, &snaps0, p, None);
        }
        if let Some(p) = corner_near(cx.sk, &lines, c.pos) {
            cx.snap(c, p, None);
        }
        cx.mark();
    }

    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        if let Some((p0, _)) = &self.first {
            let (p0, center) = (*p0, self.center);
            preview_by_clone(sk, p.construction, p.pixel_size, out, |s| {
                if center {
                    ops::center_rectangle(s, p0, c.pos);
                } else {
                    ops::rectangle(s, p0, c.pos);
                }
            });
        }
    }

    fn escape(&mut self, _cx: &mut ToolCx) -> bool {
        self.first.take().is_some()
    }
}
