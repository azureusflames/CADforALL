//! Centre circle and 3-point circle.

use super::{preview_by_clone, Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::infer::apply_snaps;
use cad_core::DVec2;
use cad_sketch::infer::Snap;
use cad_sketch::{ops, ConstraintKind, Geometry, Sketch};

pub struct CircleTool {
    three_point: bool,
    pts: Vec<(DVec2, Vec<Snap>)>,
}

impl CircleTool {
    pub fn new(three_point: bool) -> Self {
        CircleTool { three_point, pts: vec![] }
    }

    fn needed(&self) -> usize {
        if self.three_point { 3 } else { 2 }
    }
}

fn center_point(sk: &Sketch, circle: u64) -> Option<u64> {
    match sk.geometry(circle)? {
        Geometry::Circle { center, .. } => Some(*center),
        _ => None,
    }
}

/// Points on the new circle snapped to existing geometry become point-on-curve
/// constraints of the snap target's point (or tangency when the snap was on a curve).
fn rim_snaps(cx: &mut ToolCx, circle: u64, snaps: &[Snap]) {
    for s in snaps {
        use cad_sketch::infer::SnapKind as K;
        let t = s.targets.first().copied().unwrap_or(0);
        match s.kind {
            K::Endpoint | K::Center => {
                cx.sk.add_constraint(ConstraintKind::PointOnCurve { point: t, curve: circle });
            }
            K::OnCurve if cx.sk.geometry(t).is_some_and(|g| g.is_line() || g.is_circular()) => {
                cx.sk.add_tangent(circle, t);
            }
            _ => {}
        }
    }
}

impl Tool for CircleTool {
    fn kind(&self) -> ToolKind {
        if self.three_point { ToolKind::Circle3Point } else { ToolKind::Circle }
    }

    fn hint(&self) -> String {
        match (self.three_point, self.pts.len()) {
            (false, 0) => "Click the center".into(),
            (false, _) => "Click to set the radius".into(),
            (true, n) => format!("Click point {} of 3 on the circle", n + 1),
        }
    }

    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        if self.pts.iter().any(|(p, _)| (*p - c.pos).length() <= c.tol * 0.5) {
            return;
        }
        self.pts.push((c.pos, c.snaps.clone()));
        if self.pts.len() < self.needed() {
            return;
        }
        let pts = std::mem::take(&mut self.pts);
        let id = if self.three_point {
            match ops::circle_3pt(cx.sk, pts[0].0, pts[1].0, pts[2].0) {
                Ok(id) => id,
                Err(e) => return cx.fail("3-point circle", e),
            }
        } else {
            cx.sk.add_circle(pts[0].0, (pts[1].0 - pts[0].0).length())
        };
        cx.flag(id);
        if self.three_point {
            for (_, s) in &pts {
                rim_snaps(cx, id, s);
            }
        } else {
            if let Some(cp) = center_point(cx.sk, id) {
                apply_snaps(cx.sk, &pts[0].1, cp, None);
            }
            rim_snaps(cx, id, &pts[1].1);
        }
        cx.mark();
    }

    fn preview(&self, sk: &Sketch, c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        match (self.three_point, self.pts.as_slice()) {
            (false, [(ctr, _)]) => {
                let r = (c.pos - *ctr).length();
                preview_by_clone(sk, p.construction, p.pixel_size, out, |s| s.add_circle(*ctr, r));
            }
            (true, [(a, _), (b, _)]) => {
                preview_by_clone(sk, p.construction, p.pixel_size, out, |s| ops::circle_3pt(s, *a, *b, c.pos));
            }
            (true, [(a, _)]) => out.line(vec![*a, c.pos], crate::scene::DecorRole::Preview, true),
            _ => {}
        }
    }

    fn escape(&mut self, _cx: &mut ToolCx) -> bool {
        !std::mem::take(&mut self.pts).is_empty()
    }
}
