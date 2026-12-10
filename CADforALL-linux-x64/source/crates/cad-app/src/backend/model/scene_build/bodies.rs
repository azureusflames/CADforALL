//! Model bodies → render bodies (base state + preview overlay).

use super::SceneInputs;
use crate::backend::model::ids;
use crate::backend::model::tess_cache::TessCache;
use crate::scene::{RenderBody, RenderEdge, RenderVertex};
use cad_kernel::DisplayMesh;
use cad_model::regen::{Body, RegenState};
use cad_model::studio::BodyProps;
use cad_model::PartStudio;
use egui::Color32;
use std::sync::Arc;

pub fn props<'a>(studio: &'a PartStudio, b: &Body) -> Option<&'a BodyProps> {
    studio.body_props.iter().find(|p| p.body == b.id)
}

pub fn body_name(studio: &PartStudio, b: &Body) -> String {
    props(studio, b).and_then(|p| p.name.clone()).unwrap_or_else(|| b.name.clone())
}

pub fn color32(c: [f32; 4]) -> Color32 {
    let u = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(u(c[0]), u(c[1]), u(c[2]), u(c[3]))
}

fn render_body(id: u64, name: String, dm: &DisplayMesh) -> RenderBody {
    RenderBody {
        id,
        name,
        mesh: dm.mesh.clone(),
        edges: dm.edges.iter().enumerate().map(|(i, e)| RenderEdge { id: i as u64, points: e.points.clone() }).collect(),
        vertices: dm.vertices.iter().enumerate().map(|(i, p)| RenderVertex { id: i as u64, position: *p }).collect(),
        ..Default::default()
    }
}

fn same_solid(a: &Body, state: &RegenState) -> bool {
    state.body(a.id).is_some_and(|b| Arc::ptr_eq(&a.solid, &b.solid))
}

pub fn model_bodies(inp: &SceneInputs, cache: &mut TessCache, out: &mut Vec<RenderBody>) {
    for b in &inp.base.bodies {
        let dm = cache.get(&b.solid);
        let p = props(inp.studio, b);
        let mut rb = render_body(b.id.0, body_name(inp.studio, b), &dm);
        rb.color = p.and_then(|p| p.color).map(color32);
        rb.visible = !p.is_some_and(|p| p.hidden);
        if inp.preview.is_some_and(|pv| !same_solid(b, pv)) {
            rb.opacity = 0.3;
        }
        out.push(rb);
    }
    let Some(pv) = inp.preview else { return };
    for b in pv.bodies.iter().filter(|b| !same_solid(b, inp.base)) {
        let dm = cache.get(&b.solid);
        let mut rb = render_body(ids::preview_body(b.id), body_name(inp.studio, b), &dm);
        rb.color = props(inp.studio, b).and_then(|p| p.color).map(color32);
        rb.pickable = false;
        out.push(rb);
    }
}
