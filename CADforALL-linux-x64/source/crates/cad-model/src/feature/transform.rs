use crate::expr::Expr;
use crate::ids::BodyId;
use crate::refs::AxisRef;
use serde::{Deserialize, Serialize};

/// Translate and/or rotate bodies, optionally as a copy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransformFeature {
    pub bodies: Vec<BodyId>,
    pub translate: [Expr; 3],
    #[serde(default)]
    pub rotate: Option<(AxisRef, Expr)>,
    #[serde(default)]
    pub copy: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeleteBodiesFeature {
    pub bodies: Vec<BodyId>,
}
