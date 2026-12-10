//! 3D (world-space quad) part of the edited sketch's decor: highlight colours
//! of entities and dimension lines, preview / inference / box-selection lines.

use super::quads;
use super::style::HIGHLIGHT_BIAS;
use crate::render::gpu::types::QuadVertex;
use crate::scene::{DecorRole, SketchOverlay};
use crate::theme::color_util::linear_unmul;
use crate::theme::Theme;
use cad_core::DVec3;
use egui::Color32;

/// Highlight colour of an entity from the overlay's own selection state.
pub fn entity_color(t: &Theme, s: &SketchOverlay, id: u64) -> Option<Color32> {
    let d = &s.decor;
    if d.selected.contains(&id) {
        Some(t.viewport.selection)
    } else if d.hovered == Some(id) || d.related.contains(&id) {
        Some(t.viewport.preselection)
    } else {
        None
    }
}

/// Highlight colour of a dimension from the overlay's own state.
pub fn dimension_color(t: &Theme, s: &SketchOverlay, id: u64) -> Option<Color32> {
    let d = &s.decor;
    if d.selected_dimensions.contains(&id) || d.editing_dimension == Some(id) {
        Some(t.viewport.selection)
    } else if d.hovered_dimension == Some(id) {
        Some(t.viewport.preselection)
    } else {
        None
    }
}

fn role_color(t: &Theme, r: DecorRole) -> Color32 {
    match r {
        DecorRole::Preview => t.sketch.under_constrained,
        DecorRole::PreviewConstruction => t.sketch.construction,
        DecorRole::Inference => t.viewport.preselection.gamma_multiply(0.8),
        DecorRole::BoxSelect => t.viewport.selection,
        DecorRole::Warning => t.sketch.over_constrained,
    }
}

/// Dashed polyline with roughly `dashes` dash+gap pairs over its length.
pub fn dashed(out: &mut Vec<QuadVertex>, pts: &[DVec3], col: [f32; 4], w: f32, dashes: f64) {
    let total: f64 = pts.windows(2).map(|p| (p[1] - p[0]).length()).sum();
    if total <= 0.0 {
        return;
    }
    let dash = total / (dashes * 2.0);
    let mut s = 0.0;
    for p in pts.windows(2) {
        let len = (p[1] - p[0]).length();
        let mut t = 0.0;
        while t < len {
            let k = ((s + t) / dash).floor();
            let next = ((k + 1.0) * dash - s).min(len);
            if (k as i64) % 2 == 0 {
                quads::segment(out, p[0].lerp(p[1], t / len), p[0].lerp(p[1], next / len), col, w, HIGHLIGHT_BIAS);
            }
            t = next.max(t + 1e-12);
        }
        s += len;
    }
}

/// Preview / inference / box lines of the decor.
pub fn lines(out: &mut Vec<QuadVertex>, s: &SketchOverlay, t: &Theme, w: f32) {
    for l in &s.decor.lines {
        let pts: Vec<DVec3> = l.points.iter().map(|p| s.to_world(*p)).collect();
        let col = linear_unmul(role_color(t, l.role), 1.0);
        let width = if l.role == DecorRole::Inference || l.role == DecorRole::BoxSelect { 1.2 } else { w };
        if l.dashed {
            dashed(out, &pts, col, width, 24.0);
        } else {
            quads::polyline(out, &pts, col, width, HIGHLIGHT_BIAS);
        }
    }
}
