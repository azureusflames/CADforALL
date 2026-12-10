use crate::ids::BodyId;
use crate::refs::PlaneRef;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SplitFeature {
    pub bodies: Vec<BodyId>,
    pub plane: PlaneRef,
    /// Keep both halves (otherwise keep the side the plane normal points to).
    #[serde(default = "yes")]
    pub keep_both: bool,
}

fn yes() -> bool {
    true
}
