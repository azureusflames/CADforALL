//! Persistent references from features to geometry created by other features.

use crate::ids::{BodyId, FeatureId};
use cad_core::{EdgeTag, FaceTag};
use serde::{Deserialize, Serialize};

/// A face on a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FaceRef {
    pub body: BodyId,
    pub tag: FaceTag,
}

/// An edge on a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EdgeRef {
    pub body: BodyId,
    pub tag: EdgeTag,
}

/// A closed region of a sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RegionRef {
    pub sketch: FeatureId,
    pub region: u64,
}

/// An entity (curve/point) of a sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SketchEntityRef {
    pub sketch: FeatureId,
    pub entity: u64,
}

/// Something that defines a plane.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PlaneRef {
    Top,
    Front,
    Right,
    /// A construction plane feature.
    Feature(FeatureId),
    /// A planar face.
    Face(FaceRef),
}

/// Something that defines an axis / direction.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum AxisRef {
    X,
    Y,
    Z,
    /// A construction axis feature.
    Feature(FeatureId),
    /// A straight edge or the axis of a circular edge.
    Edge(EdgeRef),
    /// The axis of a cylindrical/conical face, or the normal of a planar face.
    Face(FaceRef),
    /// A sketch line.
    SketchLine(SketchEntityRef),
}

/// Any selectable thing, used by measure and generic selection lists.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Selection {
    Face(FaceRef),
    Edge(EdgeRef),
    Vertex { body: BodyId, point: [f64; 3] },
    Body(BodyId),
    Region(RegionRef),
    SketchEntity(SketchEntityRef),
    Plane(PlaneRef),
    Axis(AxisRef),
}
