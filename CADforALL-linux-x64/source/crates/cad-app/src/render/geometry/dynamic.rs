//! Per-frame geometry: highlights, planes, grid, triad, sketch overlays.

use super::style::{HIGHLIGHT_BIAS, POINT_BIAS};
use super::{grid, mesh, quads};
use crate::render::camera::Camera;
use crate::render::gpu::DynamicGeometry;
use crate::scene::{Highlights, RenderScene, SceneRef, SketchGeom, SketchStyle};
use crate::settings::viewport::ViewportSettings;
use crate::theme::color_util::linear_unmul;
use crate::theme::Theme;
use egui::Color32;

pub struct DynInputs<'a> {
    pub scene: &'a RenderScene,
    pub highlights: &'a Highlights,
    pub theme: &'a Theme,
    pub vp: &'a ViewportSettings,
    pub cam: &'a Camera,
}

pub fn build(i: &DynInputs) -> DynamicGeometry {
    let mut g = DynamicGeometry::default();
    if i.vp.show_grid {
        let spacing = (!i.vp.grid_auto).then_some(i.vp.grid_spacing);
        grid::grid(&mut g.quads, i.cam, i.theme, spacing);
    }
    if i.vp.show_planes {
        planes(i, &mut g);
    }
    sketches(i, &mut g);
    highlights(i, &mut g);
    if i.vp.show_triad {
        grid::triad(&mut g.quads, i.cam, i.theme);
    }
    g
}

fn ref_color(i: &DynInputs, r: &SceneRef) -> Option<Color32> {
    if i.highlights.is_selected(r) {
        Some(i.theme.viewport.selection)
    } else if i.highlights.hovered.as_ref() == Some(r) {
        Some(i.theme.viewport.preselection)
    } else {
        None
    }
}

fn planes(i: &DynInputs, g: &mut DynamicGeometry) {
    let v = &i.theme.viewport;
    for p in i.scene.planes.iter().filter(|p| p.visible) {
        let hl = ref_color(i, &SceneRef::Plane(p.id));
        let fill = p.color.unwrap_or(v.plane_fill);
        let fill = hl.map(|c| c.gamma_multiply(0.35)).unwrap_or(fill);
        mesh::unlit_quad(p.corners(), linear_unmul(fill, 1.0), &mut g.blend_tris);
        let border = hl.unwrap_or(v.plane_border);
        let c = p.corners();
        quads::polyline(&mut g.quads, &[c[0], c[1], c[2], c[3], c[0]], linear_unmul(border, 1.0), if hl.is_some() { 2.5 } else { 1.2 }, 0.0);
    }
}

fn sketch_color(t: &Theme, s: SketchStyle) -> Color32 {
    match s {
        SketchStyle::UnderConstrained => t.sketch.under_constrained,
        SketchStyle::FullyConstrained => t.sketch.fully_constrained,
        SketchStyle::OverConstrained => t.sketch.over_constrained,
        SketchStyle::Construction => t.sketch.construction,
    }
}

fn sketches(i: &DynInputs, g: &mut DynamicGeometry) {
    let w = i.vp.sketch_line_width;
    for s in i.scene.sketches.iter().filter(|s| s.visible) {
        let out = if s.active { &mut g.overlay_quads } else { &mut g.quads };
        for e in &s.entities {
            let r = SceneRef::SketchEntity { sketch: s.id, entity: e.id };
            let base = sketch_color(i.theme, e.style);
            let own = super::sketch_decor::entity_color(i.theme, s, e.id);
            let col = linear_unmul(ref_color(i, &r).or(own).unwrap_or(base), 1.0);
            let w = if own.is_some() { w + 1.0 } else { w };
            let pts: Vec<_> = e.geom.polyline().into_iter().map(|p| s.to_world(p)).collect();
            match &e.geom {
                SketchGeom::Point(_) => quads::point(out, pts[0], col, i.vp.vertex_size + 2.0, POINT_BIAS),
                _ if e.style == SketchStyle::Construction => dashed(out, &pts, col, w),
                _ => quads::polyline(out, &pts, col, w, HIGHLIGHT_BIAS),
            }
        }
        for d in &s.dimensions {
            let r = SceneRef::SketchDimension { sketch: s.id, dimension: d.id };
            let own = super::sketch_decor::dimension_color(i.theme, s, d.id);
            let col = linear_unmul(ref_color(i, &r).or(own).unwrap_or(i.theme.sketch.dimension), 1.0);
            for [a, b] in &d.lines {
                quads::segment(out, s.to_world(*a), s.to_world(*b), col, 1.2, HIGHLIGHT_BIAS);
            }
        }
        super::sketch_decor::lines(out, s, i.theme, w);
    }
}

/// Dashed polyline: alternate segments by arc length.
fn dashed(out: &mut Vec<crate::render::gpu::types::QuadVertex>, pts: &[cad_core::DVec3], col: [f32; 4], w: f32) {
    let total: f64 = pts.windows(2).map(|p| (p[1] - p[0]).length()).sum();
    let dash = (total / 30.0).max(1e-6);
    for p in pts.windows(2) {
        let len = (p[1] - p[0]).length();
        let n = (len / dash).ceil().max(1.0) as usize;
        for k in (0..n).step_by(2) {
            let a = p[0].lerp(p[1], k as f64 / n as f64);
            let b = p[0].lerp(p[1], ((k + 1) as f64 / n as f64).min(1.0));
            quads::segment(out, a, b, col, w, HIGHLIGHT_BIAS);
        }
    }
}

fn highlights(i: &DynInputs, g: &mut DynamicGeometry) {
    let refs = i.highlights.selected.iter().chain(i.highlights.hovered.iter());
    let ew = i.vp.edge_width.max(1.0) * 2.0 + 1.0;
    for r in refs {
        let Some(col) = ref_color(i, r) else { continue };
        match *r {
            SceneRef::Face { body, face } => {
                if let Some(b) = i.scene.body(body).filter(|b| b.visible) {
                    mesh::face_vertices(b, face, col, &mut g.highlight_tris);
                }
            }
            SceneRef::Body(body) => {
                if let Some(b) = i.scene.body(body).filter(|b| b.visible) {
                    mesh::whole_body(b, col, &mut g.highlight_tris);
                }
            }
            SceneRef::Edge { body, edge } => {
                if let Some(e) = i.scene.body(body).and_then(|b| b.edge(edge)) {
                    quads::polyline(&mut g.quads, &e.points, linear_unmul(col, 1.0), ew, HIGHLIGHT_BIAS);
                }
            }
            SceneRef::Vertex { body, vertex } => {
                if let Some(v) = i.scene.body(body).and_then(|b| b.vertices.iter().find(|v| v.id == vertex)) {
                    quads::point(&mut g.quads, v.position, linear_unmul(col, 1.0), i.vp.vertex_size + 4.0, POINT_BIAS);
                }
            }
            _ => {} // planes & sketch entities are coloured in their own builders
        }
    }
}
