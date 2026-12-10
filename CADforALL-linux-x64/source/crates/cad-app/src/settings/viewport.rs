//! 3D viewport display settings.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Projection {
    Perspective,
    Orthographic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lighting {
    pub ambient: f32,
    pub diffuse: f32,
    pub specular: f32,
    pub shininess: f32,
    /// Light follows the camera.
    pub headlight: bool,
}

impl Default for Lighting {
    fn default() -> Self {
        Self { ambient: 0.35, diffuse: 0.7, specular: 0.25, shininess: 40.0, headlight: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewportSettings {
    pub gradient_background: bool,
    pub show_grid: bool,
    /// Grid spacing picked from the zoom level.
    pub grid_auto: bool,
    /// Fixed grid spacing (mm) when `grid_auto` is off.
    pub grid_spacing: f64,
    pub show_edges: bool,
    pub show_silhouette: bool,
    pub show_vertices: bool,
    pub show_planes: bool,
    pub show_triad: bool,
    pub show_view_cube: bool,
    /// Requested MSAA samples (1, 2, 4, 8); clamped to what the GPU supports.
    pub msaa: u32,
    pub projection: Projection,
    pub fov_deg: f32,
    pub edge_width: f32,
    pub vertex_size: f32,
    pub sketch_line_width: f32,
    pub lighting: Lighting,
}

impl Default for ViewportSettings {
    fn default() -> Self {
        Self {
            gradient_background: true,
            show_grid: true,
            grid_auto: true,
            grid_spacing: 10.0,
            show_edges: true,
            show_silhouette: false,
            show_vertices: false,
            show_planes: true,
            show_triad: true,
            show_view_cube: true,
            msaa: 4,
            projection: Projection::Perspective,
            fov_deg: 35.0,
            edge_width: 1.6,
            vertex_size: 6.0,
            sketch_line_width: 2.0,
            lighting: Lighting::default(),
        }
    }
}
