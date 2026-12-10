//! Display style derived from theme + viewport settings (linear colours, sizes).

use crate::settings::viewport::ViewportSettings;
use crate::theme::Theme;
use egui::Color32;

#[derive(Clone, Debug, PartialEq)]
pub struct GeoStyle {
    pub face: Color32,
    pub edge: Color32,
    pub vertex: Color32,
    pub edge_width: f32,
    pub vertex_size: f32,
    pub show_edges: bool,
    pub show_vertices: bool,
}

impl GeoStyle {
    pub fn new(theme: &Theme, vp: &ViewportSettings) -> Self {
        Self {
            face: theme.viewport.face,
            edge: theme.viewport.edge,
            vertex: theme.viewport.vertex,
            edge_width: vp.edge_width,
            vertex_size: vp.vertex_size,
            show_edges: vp.show_edges,
            show_vertices: vp.show_vertices,
        }
    }
}

/// Depth biases in pixels: lines/points are pulled this many pixels' worth of
/// world distance towards the viewer so they win over the faces they lie on
/// (see `pull_to_eye` in quad.wgsl, docs/ISSUES.md #9).
pub const EDGE_BIAS: f32 = 3.0;
pub const HIGHLIGHT_BIAS: f32 = 4.0;
pub const POINT_BIAS: f32 = 5.0;
