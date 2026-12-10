//! The offset handle: an arrow on the active cut plane that can be dragged
//! with the primary button, plus a faint outline of the plane.

use super::geometry::SectionRuntime;
use super::state::SectionView;
use crate::render::camera::Camera;
use crate::theme::Theme;
use cad_core::{BBox3, DVec3, Plane};
use egui::{Pos2, Rect, Stroke, Vec2};

#[derive(Clone, Copy, Debug)]
pub struct Drag {
    plane: usize,
    start_offset: f64,
    start_pos: Pos2,
    /// Unit screen direction of the arrow.
    dir: Vec2,
    /// World mm per screen point along the arrow, signed for `flip`.
    mm_per_pt: f64,
}

/// Screen geometry of the active handle: (base, tip, world length).
fn arrow(view: &SectionView, cam: &Camera, rect: Rect, bbox: &BBox3) -> Option<(Pos2, Pos2, f64, DVec3, DVec3)> {
    let pl = view.planes.get(view.active)?;
    if bbox.is_empty() {
        return None;
    }
    let center = pl.point_near(bbox.center());
    let n = pl.clip().normal;
    let len = (bbox.diagonal() * 0.15).max(1.0);
    let a = cam.project(rect, center)?;
    let b = cam.project(rect, center + n * len)?;
    Some((a, b, len, center, n))
}

fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * t).distance(p)
}

/// Handle pointer input; returns true while the handle owns the pointer
/// (navigation and selection are skipped then).
pub fn interact(rt: &mut SectionRuntime, view: &mut SectionView, resp: &egui::Response, rect: Rect, cam: &Camera, bbox: &BBox3) -> bool {
    if !view.enabled {
        rt.drag = None;
        return false;
    }
    let (pressed, down, pos) = resp.ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.interact_pos()));
    if let Some(d) = rt.drag {
        if !down {
            rt.drag = None;
            return true;
        }
        if let (Some(p), Some(pl)) = (pos, view.planes.get_mut(d.plane)) {
            let (lo, hi) = pl.offset_range(bbox);
            pl.offset = (d.start_offset + (p - d.start_pos).dot(d.dir) as f64 * d.mm_per_pt).clamp(lo, hi);
        }
        resp.ctx.request_repaint();
        return true;
    }
    let Some((a, b, len, _, _)) = arrow(view, cam, rect, bbox) else { return false };
    let Some(p) = pos.filter(|p| rect.contains(*p)) else { return false };
    if !pressed || seg_dist(p, a, b) > 9.0 {
        return false;
    }
    let v = b - a;
    let flip = view.planes[view.active].flip;
    let (dir, mm_per_pt) = if v.length() > 12.0 {
        (v.normalized(), len / v.length() as f64)
    } else {
        // looking along the normal: drag up/down
        (Vec2::new(0.0, -1.0), cam.world_per_point(rect.height()))
    };
    let sign = if flip { -1.0 } else { 1.0 };
    rt.drag = Some(Drag { plane: view.active, start_offset: view.planes[view.active].offset, start_pos: p, dir, mm_per_pt: mm_per_pt * sign });
    true
}

pub fn is_dragging(rt: &SectionRuntime) -> bool {
    rt.drag.is_some()
}

/// Draw the plane outline and the arrow.
pub fn paint(painter: &egui::Painter, rt: &SectionRuntime, view: &SectionView, cam: &Camera, rect: Rect, bbox: &BBox3, theme: &Theme, hover: Option<Pos2>) {
    if !view.enabled {
        return;
    }
    let Some((a, b, _, center, n)) = arrow(view, cam, rect, bbox) else { return };
    let accent = theme.ui.accent;
    let frame = Plane::from_normal(center, n);
    let h = bbox.diagonal() * 0.55;
    let corners: Vec<Pos2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)]
        .iter()
        .filter_map(|(x, y)| cam.project(rect, center + frame.x_dir * (h * x) + frame.y_dir * (h * y)))
        .collect();
    if corners.len() == 5 {
        painter.add(egui::Shape::dashed_line(&corners, Stroke::new(1.0, accent.gamma_multiply(0.7)), 6.0, 4.0));
    }
    let hot = rt.drag.is_some() || hover.is_some_and(|p| seg_dist(p, a, b) <= 9.0);
    let col = if hot { theme.viewport.preselection } else { accent };
    let w = if hot { 3.5 } else { 2.5 };
    painter.line_segment([a, b], Stroke::new(w, col));
    painter.circle_filled(a, 4.0, col);
    let v = b - a;
    if v.length() > 4.0 {
        let d = v.normalized();
        let s = Vec2::new(-d.y, d.x);
        painter.add(egui::Shape::convex_polygon(vec![b + d * 10.0, b + s * 6.0, b - s * 6.0], col, Stroke::NONE));
    }
}
