//! Screen-space part of the edited sketch's decor: snap glyphs, constraint
//! glyphs (icons) and free labels, painted with egui on top of the 3D image.

use super::camera::Camera;
use crate::scene::{GlyphState, SketchOverlay, SnapGlyphKind};
use crate::theme::Theme;
use egui::{vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke};

const GLYPH: f32 = 18.0;

fn snap_glyph(p: &Painter, at: Pos2, k: SnapGlyphKind, col: Color32) {
    let s = Stroke::new(1.8, col);
    let r = 5.0;
    match k {
        SnapGlyphKind::Endpoint => {
            p.rect_stroke(Rect::from_center_size(at, vec2(2.0 * r, 2.0 * r)), 0.0, s, egui::StrokeKind::Middle);
        }
        SnapGlyphKind::Midpoint => {
            p.add(Shape::closed_line(vec![at + vec2(0.0, -r - 1.0), at + vec2(r + 1.0, r), at + vec2(-r - 1.0, r)], s));
        }
        SnapGlyphKind::Center => {
            p.circle_stroke(at, r, s);
            p.circle_filled(at, 1.5, col);
        }
        SnapGlyphKind::Intersection => {
            p.line_segment([at + vec2(-r, -r), at + vec2(r, r)], s);
            p.line_segment([at + vec2(-r, r), at + vec2(r, -r)], s);
        }
        SnapGlyphKind::OnCurve => {
            p.circle_stroke(at, r * 0.7, s);
        }
        SnapGlyphKind::Horizontal | SnapGlyphKind::Vertical | SnapGlyphKind::Perpendicular | SnapGlyphKind::Tangent => {
            // small tag next to the cursor
            let c = at + vec2(14.0, -14.0);
            match k {
                SnapGlyphKind::Horizontal => {
                    p.line_segment([c + vec2(-r, 0.0), c + vec2(r, 0.0)], s);
                }
                SnapGlyphKind::Vertical => {
                    p.line_segment([c + vec2(0.0, -r), c + vec2(0.0, r)], s);
                }
                SnapGlyphKind::Perpendicular => {
                    p.line_segment([c + vec2(-r, r), c + vec2(r, r)], s);
                    p.line_segment([c + vec2(0.0, r), c + vec2(0.0, -r)], s);
                }
                _ => {
                    p.circle_stroke(c + vec2(0.0, 2.0), r * 0.7, s);
                    p.line_segment([c + vec2(-r, -r * 0.4 - 1.5), c + vec2(r, -r * 0.4 - 1.5)], s);
                }
            }
        }
    }
}

fn glyph_colors(t: &Theme, st: GlyphState) -> (Color32, Color32) {
    match st {
        GlyphState::Normal => (t.ui.border, t.ui.text),
        GlyphState::Hovered => (t.viewport.preselection, t.viewport.preselection),
        GlyphState::Selected => (t.viewport.selection, t.viewport.selection),
        GlyphState::Conflict => (t.sketch.over_constrained, t.sketch.over_constrained),
    }
}

/// Paint the decor of every active sketch overlay.
pub fn paint(painter: &Painter, rect: Rect, cam: &Camera, s: &SketchOverlay, theme: &Theme) {
    let d = &s.decor;
    let proj = |p| cam.project(rect, s.to_world(p)).filter(|q| rect.contains(*q));
    for g in &d.glyphs {
        let Some(at) = proj(g.pos) else { continue };
        let r = Rect::from_center_size(at, vec2(GLYPH, GLYPH));
        let (border, fg) = glyph_colors(theme, g.state);
        painter.rect_filled(r, 3.0, theme.ui.panel_bg.gamma_multiply(0.9));
        painter.rect_stroke(r, 3.0, Stroke::new(1.0, border), egui::StrokeKind::Inside);
        crate::icons::paint(painter, r.shrink(1.5), g.icon, fg, fg);
    }
    let font = FontId::proportional(14.0);
    for l in &d.labels {
        let Some(at) = proj(l.pos) else { continue };
        let galley = painter.layout_no_wrap(l.text.clone(), font.clone(), theme.ui.text);
        let at = at + vec2(12.0, 12.0);
        let bg = Rect::from_min_size(at, galley.size() + vec2(8.0, 4.0));
        painter.rect_filled(bg, 3.0, theme.ui.panel_bg.gamma_multiply(0.85));
        painter.galley(bg.min + vec2(4.0, 2.0), galley, theme.ui.text);
    }
    for sn in &d.snaps {
        if let Some(at) = proj(sn.pos) {
            snap_glyph(painter, at, sn.kind, theme.viewport.preselection);
        }
    }
}

/// Border drawn around a dimension text that is being typed.
pub fn editing_frame(painter: &Painter, bg: Rect, theme: &Theme) {
    painter.rect_stroke(bg.expand(1.0), 3.0, Stroke::new(1.5, theme.ui.accent), egui::StrokeKind::Outside);
}
