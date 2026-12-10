use crate::expr::Expr;
use crate::refs::{AxisRef, PlaneRef};
use serde::{Deserialize, Serialize};

/// Construction plane.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaneFeature {
    pub def: PlaneDef,
    #[serde(default)]
    pub flip: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PlaneDef {
    /// Parallel to `base` at `distance`.
    Offset { base: PlaneRef, distance: Expr },
    /// Rotated from `base` about `axis` by `angle`.
    Angle { base: PlaneRef, axis: AxisRef, angle: Expr },
    /// Midway between two (parallel) planes.
    Midplane { a: PlaneRef, b: PlaneRef },
    /// Normal to an axis/edge, through a point at parameter `t` (0..1) along it.
    NormalToAxis { axis: AxisRef, offset: Expr },
    /// Through three points.
    ThreePoints { points: [[f64; 3]; 3] },
}
