use crate::expr::Expr;
use crate::ids::BodyId;
use crate::refs::AxisRef;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinearPatternFeature {
    pub bodies: Vec<BodyId>,
    pub direction: AxisRef,
    pub count: Expr,
    pub spacing: Expr,
    #[serde(default)]
    pub flip: bool,
    #[serde(default)]
    pub second: Option<(AxisRef, Expr, Expr)>,
    /// Union instances with the original body.
    #[serde(default = "yes")]
    pub merge: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CircularPatternFeature {
    pub bodies: Vec<BodyId>,
    pub axis: AxisRef,
    pub count: Expr,
    /// Total angle covered (360 deg = equal spacing around).
    pub angle: Expr,
    #[serde(default)]
    pub flip: bool,
    #[serde(default = "yes")]
    pub merge: bool,
}

fn yes() -> bool {
    true
}
