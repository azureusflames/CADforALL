use super::common::OpKind;
use crate::ids::BodyId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BooleanFeature {
    /// Add (union), Remove (targets minus tools) or Intersect. `New` behaves like Add.
    pub op: OpKind,
    pub targets: Vec<BodyId>,
    pub tools: Vec<BodyId>,
    #[serde(default)]
    pub keep_tools: bool,
}
