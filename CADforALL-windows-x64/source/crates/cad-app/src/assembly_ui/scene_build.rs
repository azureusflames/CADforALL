//! Build the viewport scene from the assembly: transformed instance meshes,
//! connector triads, interference tinting, exploded offsets. Cached by a hash
//! of everything that influences geometry.

use super::ids::{self, BodyKind};
use super::library::PartLibrary;
use super::state::Tool;
use super::triad::{triad_colors, triad_mesh};
use super::AssemblyEditor;
use crate::scene::{Highlights, RenderBody, RenderEdge, RenderScene, RenderVertex, SceneRef};
use cad_assembly::util::exploded_transforms;
use cad_assembly::{Assembly, ConnectorId, Frame, InstanceId};
use cad_core::{BBox3, DMat4};
use cad_mesh::Mesh;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Clone, Debug, Default)]
pub struct SceneCache {
    key: Option<u64>,
    scene: RenderScene,
}

impl SceneCache {
    pub fn invalidate(&mut self) {
        self.key = None;
    }
}

fn hash_mat(h: &mut DefaultHasher, m: &DMat4) {
    for v in m.to_cols_array() {
        v.to_bits().hash(h);
    }
}

fn hash_frame(h: &mut DefaultHasher, f: &Frame) {
    for v in [f.origin, f.z, f.x] {
        for c in v.to_array() {
            c.to_bits().hash(h);
        }
    }
}

fn scene_key(ed: &AssemblyEditor, asm: &Assembly, parts: &PartLibrary) -> u64 {
    let mut h = DefaultHasher::new();
    parts.revision().hash(&mut h);
    for i in &asm.instances {
        (i.id, &i.part, i.hidden, i.suppressed).hash(&mut h);
        hash_mat(&mut h, &i.transform);
    }
    for c in &asm.mate_connectors {
        c.id.hash(&mut h);
        hash_frame(&mut h, &c.frame);
    }
    for id in visible_connectors(ed, asm) {
        id.hash(&mut h);
    }
    if let Some(p) = &ed.hover {
        (p.instance, p.existing).hash(&mut h);
        hash_frame(&mut h, &p.inferred.frame);
    }
    if let Tool::Mate(m) = &ed.tool
        && let Some(p) = &m.first
    {
        (1u8, p.instance).hash(&mut h);
        hash_frame(&mut h, &p.inferred.frame);
    }
    (ed.explode.enabled, ed.explode.progress.to_bits(), ed.explode.steps.len(), ed.show_interference).hash(&mut h);
    if let Some(list) = &ed.analysis.interference {
        for i in list {
            (i.a, i.b).hash(&mut h);
        }
    }
    h.finish()
}

/// Connectors whose triads are shown: those of selected mates, of the mate
/// being edited, or all when "show connectors" is on.
pub fn visible_connectors(ed: &AssemblyEditor, asm: &Assembly) -> Vec<ConnectorId> {
    if ed.show_connectors || matches!(ed.tool, Tool::Mate(_)) {
        return asm.mate_connectors.iter().map(|c| c.id).collect();
    }
    let mut mates = ed.sel.mates.clone();
    if let Some(super::state::ActiveDialog { purpose: super::state::DialogPurpose::Mate { mate, .. }, .. }) = &ed.dialog {
        mates.push(*mate);
    }
    asm.mates.iter().filter(|m| mates.contains(&m.id)).flat_map(|m| [m.a, m.b]).collect()
}

/// Current display transforms (exploded if enabled).
pub fn display_transforms(ed: &AssemblyEditor, asm: &Assembly) -> HashMap<InstanceId, DMat4> {
    if ed.explode.enabled && !ed.explode.steps.is_empty() {
        exploded_transforms(asm, &ed.explode.steps, ed.explode.progress)
    } else {
        asm.active_instances().map(|i| (i.id, i.transform)).collect()
    }
}

fn transform_mesh(m: &Mesh, t: &DMat4) -> Mesh {
    let mut out = Mesh { positions: m.positions.iter().map(|p| t.transform_point3(*p)).collect(), triangles: m.triangles.clone(), face_ids: m.face_ids.clone() };
    if t.determinant() < 0.0 {
        out.triangles.iter_mut().for_each(|t| t.swap(1, 2));
    }
    out
}

fn instance_body(asm: &Assembly, id: InstanceId, t: &DMat4, parts: &PartLibrary) -> Option<RenderBody> {
    let inst = asm.instance(id)?;
    let part = parts.get(&inst.part)?;
    let dm = &part.mesh;
    Some(RenderBody {
        id: ids::instance_body(id),
        name: inst.name.clone(),
        mesh: transform_mesh(&dm.mesh, t),
        edges: dm.edges.iter().enumerate().map(|(k, e)| RenderEdge { id: k as u64, points: e.points.iter().map(|p| t.transform_point3(*p)).collect() }).collect(),
        vertices: dm.vertices.iter().enumerate().map(|(k, p)| RenderVertex { id: k as u64, position: t.transform_point3(*p) }).collect(),
        visible: !inst.hidden,
        ..Default::default()
    })
}

/// Triad axis length: a fraction of the assembly size.
pub fn triad_size(scene_bbox: &BBox3) -> f64 {
    if scene_bbox.is_empty() { 10.0 } else { (scene_bbox.diagonal() * 0.06).clamp(1.0, 200.0) }
}

fn triad_body(id: u64, frame: &Frame, size: f64, ed: &AssemblyEditor, alpha: f32) -> RenderBody {
    let v = &ed.theme.viewport;
    RenderBody {
        id,
        name: "Mate connector".into(),
        mesh: triad_mesh(frame, size),
        face_colors: triad_colors(v.axis_x, v.axis_y, v.axis_z, v.preselection),
        opacity: alpha,
        smooth: false,
        ..Default::default()
    }
}

fn build(ed: &AssemblyEditor, asm: &Assembly, parts: &PartLibrary) -> RenderScene {
    let xf = display_transforms(ed, asm);
    let mut scene = RenderScene::default();
    let clash: Vec<InstanceId> = match (&ed.analysis.interference, ed.show_interference) {
        (Some(list), true) => list.iter().flat_map(|i| [i.a, i.b]).collect(),
        _ => Vec::new(),
    };
    for inst in asm.active_instances() {
        let t = xf.get(&inst.id).copied().unwrap_or(inst.transform);
        if let Some(mut b) = instance_body(asm, inst.id, &t, parts) {
            if clash.contains(&inst.id) {
                b.color = Some(ed.theme.ui.error);
            }
            scene.bodies.push(b);
        }
    }
    let size = triad_size(&scene.bbox());
    for cid in visible_connectors(ed, asm) {
        let Some(c) = asm.connector(cid) else { continue };
        let Some(t) = xf.get(&c.instance) else { continue };
        scene.bodies.push(triad_body(ids::triad_body(cid), &c.frame.transformed(t), size, ed, 1.0));
    }
    let world = |p: &super::state::ConnectorPick| xf.get(&p.instance).map(|t| p.inferred.frame.transformed(t));
    if let Tool::Mate(m) = &ed.tool
        && let Some(f) = m.first.as_ref().and_then(world)
    {
        scene.bodies.push(triad_body(ids::PENDING_TRIAD, &f, size, ed, 1.0));
    }
    if let Some(f) = ed.hover.as_ref().and_then(world) {
        scene.bodies.push(triad_body(ids::PREVIEW_TRIAD, &f, size, ed, 0.6));
    }
    scene
}

pub fn scene<'a>(ed: &'a mut AssemblyEditor, asm: &Assembly, parts: &PartLibrary) -> &'a RenderScene {
    let key = scene_key(ed, asm, parts);
    if ed.scene_cache.key != Some(key) {
        let rev = ed.scene_cache.scene.revision;
        let mut s = build(ed, asm, parts);
        s.revision = rev.wrapping_add(1);
        ed.scene_cache = SceneCache { key: Some(key), scene: s };
    }
    &ed.scene_cache.scene
}

pub fn highlights(ed: &AssemblyEditor) -> Highlights {
    let mut h = Highlights { hovered: ed.hover_ref, selected: Vec::new() };
    for i in &ed.sel.instances {
        h.selected.push(SceneRef::Body(ids::instance_body(*i)));
    }
    if let Some(r) = h.hovered
        && let SceneRef::Face { body, .. } | SceneRef::Edge { body, .. } | SceneRef::Vertex { body, .. } = r
        && matches!(ids::decode_body(body), BodyKind::Preview)
    {
        h.hovered = None;
    }
    h
}
