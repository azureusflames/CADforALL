use super::common::BodyOp;
use crate::expr::Expr;
use crate::refs::PlaneRef;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PrimitiveShape {
    Box { x: Expr, y: Expr, z: Expr },
    Cylinder { radius: Expr, height: Expr },
    Cone { r1: Expr, r2: Expr, height: Expr },
    Sphere { radius: Expr },
    Torus { major: Expr, minor: Expr },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrimitiveFeature {
    pub shape: PrimitiveShape,
    pub plane: PlaneRef,
    pub op: BodyOp,
}
