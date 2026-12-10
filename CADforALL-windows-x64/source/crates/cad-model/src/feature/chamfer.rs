use crate::expr::Expr;
use crate::refs::EdgeRef;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ChamferKind {
    Equal(Expr),
    TwoDistances(Expr, Expr),
    DistanceAngle(Expr, Expr),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChamferFeature {
    pub edges: Vec<EdgeRef>,
    pub kind: ChamferKind,
    #[serde(default)]
    pub tangent_propagation: bool,
}
