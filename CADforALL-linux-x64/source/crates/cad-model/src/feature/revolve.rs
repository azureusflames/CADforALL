use super::common::BodyOp;
use crate::expr::Expr;
use crate::refs::{AxisRef, RegionRef};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RevolveExtent {
    Full,
    OneSide(Expr),
    Symmetric(Expr),
    TwoSides(Expr, Expr),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RevolveFeature {
    pub regions: Vec<RegionRef>,
    pub axis: AxisRef,
    pub extent: RevolveExtent,
    #[serde(default)]
    pub flip: bool,
    pub op: BodyOp,
}
