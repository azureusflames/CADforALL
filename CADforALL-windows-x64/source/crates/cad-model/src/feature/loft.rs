use super::common::BodyOp;
use crate::refs::RegionRef;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoftFeature {
    /// Ordered profiles (one region each).
    pub sections: Vec<RegionRef>,
    #[serde(default)]
    pub closed: bool,
    pub op: BodyOp,
}
