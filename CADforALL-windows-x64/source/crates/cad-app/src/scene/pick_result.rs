//! Identifiers of pickable things and the result of a pick.

use cad_core::DVec3;
use serde::{Deserialize, Serialize};

/// A reference to something selectable in the viewport.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SceneRef {
    Body(u64),
    Face { body: u64, face: u32 },
    Edge { body: u64, edge: u64 },
    Vertex { body: u64, vertex: u64 },
    Plane(u64),
    SketchEntity { sketch: u64, entity: u64 },
    SketchDimension { sketch: u64, dimension: u64 },
    Origin,
}

impl SceneRef {
    /// Selection-filter category, used by dialog selection fields.
    pub fn kind(&self) -> SelectKind {
        match self {
            Self::Body(_) => SelectKind::Body,
            Self::Face { .. } => SelectKind::Face,
            Self::Edge { .. } => SelectKind::Edge,
            Self::Vertex { .. } | Self::Origin => SelectKind::Vertex,
            Self::Plane(_) => SelectKind::Plane,
            Self::SketchEntity { .. } => SelectKind::SketchEntity,
            Self::SketchDimension { .. } => SelectKind::SketchDimension,
        }
    }

    /// Short human label for lists/status bar.
    pub fn label(&self) -> String {
        match self {
            Self::Body(b) => format!("Body {b}"),
            Self::Face { body, face } => format!("Face {face} (body {body})"),
            Self::Edge { body, edge } => format!("Edge {edge} (body {body})"),
            Self::Vertex { body, vertex } => format!("Vertex {vertex} (body {body})"),
            Self::Plane(p) => format!("Plane {p}"),
            Self::SketchEntity { sketch, entity } => format!("Sketch {sketch} entity {entity}"),
            Self::SketchDimension { sketch, dimension } => format!("Sketch {sketch} dim {dimension}"),
            Self::Origin => "Origin".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SelectKind {
    Body,
    Face,
    Edge,
    Vertex,
    Plane,
    SketchEntity,
    SketchDimension,
    /// Closed sketch region (reported by the model; the viewport reports faces of a region body).
    SketchRegion,
}

impl SelectKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Body => "parts",
            Self::Face => "faces",
            Self::Edge => "edges",
            Self::Vertex => "vertices",
            Self::Plane => "planes",
            Self::SketchEntity => "sketch entities",
            Self::SketchDimension => "dimensions",
            Self::SketchRegion => "sketch regions",
        }
    }
}

/// Result of a viewport pick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PickResult {
    pub target: SceneRef,
    /// World-space hit point (closest point on edges / vertex position).
    pub point: DVec3,
    /// Distance from the eye along the ray (for sorting).
    pub depth: f64,
    /// Screen distance from the cursor in points (0 for surface hits).
    pub screen_distance: f32,
}
