//! 2D egui-painted overlays on top of the 3D image: dimension text, plane labels.

use super::camera::Camera;
use crate::scene::{Highlights, RenderScene, SceneRef};
use crate::theme::Theme;
use egui::{Align2, FontId, Painter, Rect};

pub fn paint(painter: &Painter, rect: Rect, cam: &Camera, scene: &RenderScene, hl: &Highlights, theme: &Theme, show_planes: bool) {
    let font = FontId::proportional(14.0);
    for s in scene.sketches.iter().filter(|s| s.visible) {
        for d in &s.dimensions {
            let Some(p) = cam.project(rect, s.to_world(d.anchor)) else { continue };
            if !rect.contains(p) {
                continue;
            }
            let r = SceneRef::SketchDimension { sketch: s.id, dimension: d.id };
            let col = if hl.is_selected(&r) {
                theme.viewport.selection
            } else if hl.hovered == Some(r) {
                theme.viewport.preselection
            } else {
                super::geometry::sketch_decor::dimension_color(theme, s, d.id).unwrap_or(theme.sketch.dimension)
            };
            let galley = painter.layout_no_wrap(d.text.clone(), font.clone(), col);
            let bg = Rect::from_center_size(p, galley.size() + egui::vec2(8.0, 4.0));
            painter.rect_filled(bg, 3.0, theme.ui.panel_bg.gamma_multiply(0.85));
            if s.decor.editing_dimension == Some(d.id) {
                super::sketch_decor::editing_frame(painter, bg, theme);
            }
            painter.galley(bg.min + egui::vec2(4.0, 2.0), galley, col);
        }
        if s.active {
            super::sketch_decor::paint(painter, rect, cam, s, theme);
        }
    }
    if show_planes {
        for p in scene.planes.iter().filter(|p| p.visible) {
            let corner = p.corners()[3];
            if let Some(s) = cam.project(rect, corner).filter(|s| rect.contains(*s)) {
                painter.text(s + egui::vec2(4.0, 2.0), Align2::LEFT_TOP, &p.label, font.clone(), theme.viewport.plane_border);
            }
        }
    }
}
