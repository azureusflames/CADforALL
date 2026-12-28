//! Conversion between viewport picks ([`SceneRef`]) and persistent model
//! references ([`Selection`]: faces/edges by tag, regions, planes, axes…),
//! resolved against the regeneration state shown in the viewport.

use super::ids;
use super::tess_cache::TessCache;
use crate::scene::SceneRef;
use cad_kernel::DisplayMesh;
use cad_model::regen::RegenState;
use cad_model::{AxisRef, EdgeRef, FaceRef, RegionRef, Selection, SketchEntityRef};
use std::sync::Arc;

pub struct RefMap<'a> {
    pub state: &'a RegenState,
    pub cache: &'a TessCache,
}

impl<'a> RefMap<'a> {
    pub fn new(state: &'a RegenState, cache: &'a TessCache) -> Self {
        RefMap { state, cache }
    }

    fn mesh(&self, scene_body: u64) -> Option<(cad_model::BodyId, Arc<DisplayMesh>)> {
        let id = ids::model_body(scene_body)?;
        let b = self.state.body(id)?;
        Some((id, self.cache.peek(&b.solid)?))
    }

    /// Viewport pick → model reference.
    pub fn to_model(&self, r: &SceneRef) -> Option<Selection> {
        match *r {
            SceneRef::Body(b) => ids::model_body(b).filter(|id| self.state.body(*id).is_some()).map(Selection::Body),
            SceneRef::Face { body, face } => {
                if let Some(sketch) = ids::region_sketch(body) {
                    let sk = self.state.sketches.get(&sketch)?;
                    let reg = sk.regions.get(face as usize)?;
                    return Some(Selection::Region(RegionRef { sketch, region: reg.id }));
                }
                let (id, dm) = self.mesh(body)?;
                Some(Selection::Face(FaceRef { body: id, tag: *dm.face_tags.get(face as usize)? }))
            }
            SceneRef::Edge { body, edge } => {
                let (id, dm) = self.mesh(body)?;
                Some(Selection::Edge(EdgeRef { body: id, tag: dm.edges.get(edge as usize)?.tag }))
            }
            SceneRef::Vertex { body, vertex } => {
                let (id, dm) = self.mesh(body)?;
                Some(Selection::Vertex { body: id, point: dm.vertices.get(vertex as usize)?.to_array() })
            }
            SceneRef::Plane(p) => ids::plane_ref(p).map(Selection::Plane),
            SceneRef::SketchEntity { sketch, entity } => match ids::axis_feature(sketch) {
                Some(ax) => Some(Selection::Axis(AxisRef::Feature(ax))),
                None => Some(Selection::SketchEntity(SketchEntityRef { sketch: cad_model::FeatureId(sketch), entity })),
            },
            SceneRef::SketchDimension { .. } => None,
            SceneRef::Origin => Some(Selection::Vertex { body: cad_model::BodyId(0), point: [0.0; 3] }),
        }
    }

    /// Model reference → viewport item (None when not currently displayed).
    pub fn to_scene(&self, s: &Selection) -> Option<SceneRef> {
        match s {
            Selection::Body(b) => self.state.body(*b).map(|_| SceneRef::Body(b.0)),
            Selection::Face(f) => {
                let (_, dm) = self.mesh(f.body.0)?;
                let i = dm.face_tags.iter().position(|t| *t == f.tag)?;
                Some(SceneRef::Face { body: f.body.0, face: i as u32 })
            }
            Selection::Edge(e) => {
                let (_, dm) = self.mesh(e.body.0)?;
                let i = dm.edges.iter().position(|x| x.tag == e.tag)?;
                Some(SceneRef::Edge { body: e.body.0, edge: i as u64 })
            }
            Selection::Vertex { body, point } => {
                let p = cad_core::DVec3::from_array(*point);
                if body.0 != 0
                    && let Some((_, dm)) = self.mesh(body.0)
                    && let Some(i) = dm.vertices.iter().position(|v| v.distance(p) < 1e-9)
                {
                    return Some(SceneRef::Vertex { body: body.0, vertex: i as u64 });
                }
                for b in &self.state.bodies {
                    if let Some(dm) = self.cache.peek(&b.solid)
                        && let Some(i) = dm.vertices.iter().position(|v| v.distance(p) < 1e-6)
                    {
                        return Some(SceneRef::Vertex { body: b.id.0, vertex: i as u64 });
                    }
                }
                if p.length() < 1e-9 {
                    return Some(SceneRef::Origin);
                }
                let mut h = std::hash::DefaultHasher::new();
                use std::hash::{Hash, Hasher};
                for c in point {
                    c.to_bits().hash(&mut h);
                }
                Some(SceneRef::Vertex { body: ids::STORED_POINT_BODY, vertex: h.finish() })
            }
            Selection::Region(r) => {
                let sk = self.state.sketches.get(&r.sketch)?;
                let i = sk.regions.iter().position(|x| x.id == r.region)?;
                Some(SceneRef::Face { body: ids::region_body(r.sketch), face: i as u32 })
            }
            Selection::SketchEntity(e) => Some(SceneRef::SketchEntity { sketch: e.sketch.0, entity: e.entity }),
            Selection::Plane(p) => match p {
                cad_model::PlaneRef::Face(f) => self.to_scene(&Selection::Face(*f)),
                p => ids::plane_scene_id(p).map(SceneRef::Plane),
            },
            Selection::Axis(a) => match a {
                AxisRef::Feature(f) => Some(SceneRef::SketchEntity { sketch: ids::axis_sketch(*f), entity: 0 }),
                AxisRef::Edge(e) => self.to_scene(&Selection::Edge(*e)),
                AxisRef::Face(f) => self.to_scene(&Selection::Face(*f)),
                AxisRef::SketchLine(l) => self.to_scene(&Selection::SketchEntity(*l)),
                AxisRef::X | AxisRef::Y | AxisRef::Z => None,
            },
        }
    }

    /// Body that a selection belongs to (bodies, faces, edges, vertices).
    pub fn body_of(s: &Selection) -> Option<cad_model::BodyId> {
        match s {
            Selection::Body(b) => Some(*b),
            Selection::Face(f) => Some(f.body),
            Selection::Edge(e) => Some(e.body),
            Selection::Vertex { body, .. } if body.0 != 0 => Some(*body),
            _ => None,
        }
    }
}
