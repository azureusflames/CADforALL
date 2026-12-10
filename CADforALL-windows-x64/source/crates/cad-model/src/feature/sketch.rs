use crate::refs::PlaneRef;
use serde::{Deserialize, Serialize};

/// A constrained 2D sketch on a plane or planar face.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SketchFeature {
    pub plane: PlaneRef,
    pub sketch: cad_sketch::Sketch,
}
