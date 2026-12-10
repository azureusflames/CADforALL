//! Display tessellation.
use crate::solid::Solid;
use cad_core::{DVec3, EdgeTag, FaceTag};
use cad_mesh::Mesh;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DisplayEdge {
    pub tag: EdgeTag,
    pub points: Vec<DVec3>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DisplayMesh {
    /// `face_ids` index `face_tags`.
    pub mesh: Mesh,
    pub face_tags: Vec<FaceTag>,
    pub edges: Vec<DisplayEdge>,
    pub vertices: Vec<DVec3>,
}

/// The solid's tessellation as a display mesh.
///
/// The mesh is the one built with the solid (its fineness is the
/// [`crate::resolution::Resolution`] that was current when the solid was
/// built — the document's model resolution during regeneration). There are
/// no tolerance parameters: faces that went through booleans have polyline
/// trims, so a finer mesh can only come from rebuilding at a finer
/// resolution (see ADR-025 and `cad_model::regen::regenerate_at`).
pub fn tessellate(s: &Solid) -> DisplayMesh {
    DisplayMesh {
        mesh: s.mesh.clone(),
        face_tags: s.faces.iter().map(|f| f.tag).collect(),
        edges: s.edges.iter().map(|e| DisplayEdge { tag: e.tag, points: e.points.clone() }).collect(),
        vertices: s.vertices.clone(),
    }
}
