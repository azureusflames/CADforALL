use super::common::BodyOp;
use crate::expr::Expr;
use crate::refs::{EdgeRef, RegionRef, SketchEntityRef};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SweepPath {
    /// Connected sketch curves (in order or not — they get chained).
    SketchCurves(Vec<SketchEntityRef>),
    /// Connected model edges.
    Edges(Vec<EdgeRef>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SweepFeature {
    pub regions: Vec<RegionRef>,
    pub path: SweepPath,
    #[serde(default)]
    pub keep_orientation: bool,
    #[serde(default)]
    pub twist: Option<Expr>,
    pub op: BodyOp,
}
