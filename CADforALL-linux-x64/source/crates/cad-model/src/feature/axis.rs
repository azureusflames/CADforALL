use crate::refs::{AxisRef, PlaneRef};
use serde::{Deserialize, Serialize};

/// Construction axis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AxisFeature {
    pub def: AxisDef,
    #[serde(default)]
    pub flip: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum AxisDef {
    /// Along an edge / face axis / sketch line.
    From(AxisRef),
    /// Intersection line of two planes.
    TwoPlanes { a: PlaneRef, b: PlaneRef },
    /// Through two points.
    TwoPoints { a: [f64; 3], b: [f64; 3] },
}
