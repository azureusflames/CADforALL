use crate::expr::Expr;
use crate::ids::BodyId;
use crate::refs::FaceRef;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShellFeature {
    /// Faces to remove (open). May be empty for a hollow closed body (then `body` is used).
    pub faces: Vec<FaceRef>,
    #[serde(default)]
    pub body: Option<BodyId>,
    pub thickness: Expr,
    #[serde(default)]
    pub outward: bool,
}
