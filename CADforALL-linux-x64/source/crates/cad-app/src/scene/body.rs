//! Solid / surface bodies with their edges and vertices.

use cad_core::DVec3;
use cad_mesh::Mesh;
use egui::Color32;
use std::collections::HashMap;

/// A visible edge polyline (already discretised by the producer).
#[derive(Clone, Debug, Default)]
pub struct RenderEdge {
    pub id: u64,
    pub points: Vec<DVec3>,
}

/// A visible topological vertex.
#[derive(Clone, Debug, Default)]
pub struct RenderVertex {
    pub id: u64,
    pub position: DVec3,
}

#[derive(Clone, Debug)]
pub struct RenderBody {
    pub id: u64,
    pub name: String,
    /// Triangles with per-triangle `face_ids` (the face id reported by picking).
    pub mesh: Mesh,
    /// Optional per-face colour overrides (keyed by mesh face id).
    pub face_colors: HashMap<u32, Color32>,
    /// Body colour; `None` uses the theme face colour.
    pub color: Option<Color32>,
    pub edges: Vec<RenderEdge>,
    pub vertices: Vec<RenderVertex>,
    pub visible: bool,
    /// 0..1, < 1 draws the body transparent.
    pub opacity: f32,
    /// Average normals inside a face (true) or use flat per-triangle normals (false).
    pub smooth: bool,
    /// False: drawn but ignored by picking (e.g. feature previews).
    pub pickable: bool,
}

impl Default for RenderBody {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            mesh: Mesh::default(),
            face_colors: HashMap::new(),
            color: None,
            edges: Vec::new(),
            vertices: Vec::new(),
            visible: true,
            opacity: 1.0,
            smooth: true,
            pickable: true,
        }
    }
}

impl RenderBody {
    /// Colour of a face: override, then body colour, then `fallback`.
    pub fn face_color(&self, face: u32, fallback: Color32) -> Color32 {
        self.face_colors.get(&face).copied().or(self.color).unwrap_or(fallback)
    }

    pub fn edge(&self, id: u64) -> Option<&RenderEdge> {
        self.edges.iter().find(|e| e.id == id)
    }

    /// Indices of the triangles that belong to `face`.
    pub fn face_triangles(&self, face: u32) -> impl Iterator<Item = usize> + '_ {
        self.mesh.face_ids.iter().enumerate().filter(move |(_, f)| **f == face).map(|(i, _)| i)
    }
}
