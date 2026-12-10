//! Viewport display settings page.

use super::widgets::*;
use super::Changes;
use crate::settings::viewport::Projection;
use crate::settings::Settings;

pub fn show(ui: &mut egui::Ui, s: &mut Settings, ch: &mut Changes) {
    let v = &mut s.viewport;
    grid(ui, "viewport", |ui| {
        row_combo(ui, "Projection", &mut v.projection, &[Projection::Perspective, Projection::Orthographic], |p| format!("{p:?}"), ch);
        row_drag(ui, "Field of view", &mut v.fov_deg, 5.0..=120.0, 0.2, " deg", ch);
        row_check(ui, "Gradient background", &mut v.gradient_background, ch);
        row_check(ui, "Show grid", &mut v.show_grid, ch);
        row_check(ui, "Automatic grid spacing", &mut v.grid_auto, ch);
        if !v.grid_auto {
            row_drag(ui, "Grid spacing", &mut v.grid_spacing, 0.01..=10000.0, 0.1, " mm", ch);
        }
        row_check(ui, "Show edges", &mut v.show_edges, ch);
        row_check(ui, "Show silhouette edges", &mut v.show_silhouette, ch);
        row_check(ui, "Show vertices", &mut v.show_vertices, ch);
        row_check(ui, "Show planes", &mut v.show_planes, ch);
        row_check(ui, "Show origin triad", &mut v.show_triad, ch);
        row_check(ui, "Show view cube", &mut v.show_view_cube, ch);
        row_drag(ui, "Edge width", &mut v.edge_width, 0.5..=8.0, 0.05, " px", ch);
        row_drag(ui, "Vertex size", &mut v.vertex_size, 2.0..=20.0, 0.1, " px", ch);
        row_drag(ui, "Sketch line width", &mut v.sketch_line_width, 0.5..=8.0, 0.05, " px", ch);
        row_combo(ui, "Anti-aliasing (MSAA)", &mut v.msaa, &[1, 2, 4, 8], |m| if m == 1 { "Off".into() } else { format!("{m}x") }, ch);
    });
    ui.add_space(8.0);
    ui.heading("Lighting");
    let l = &mut v.lighting;
    grid(ui, "lighting", |ui| {
        row_slider(ui, "Ambient", &mut l.ambient, 0.0..=1.0, ch);
        row_slider(ui, "Diffuse", &mut l.diffuse, 0.0..=1.5, ch);
        row_slider(ui, "Specular", &mut l.specular, 0.0..=1.0, ch);
        row_slider(ui, "Shininess", &mut l.shininess, 1.0..=200.0, ch);
        row_check(ui, "Light follows camera", &mut l.headlight, ch);
    });
    ui.label("Viewport colours (background, faces, selection…) are part of the theme.");
}
