use crate::ids::BodyId;
use crate::refs::PlaneRef;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MirrorFeature {
    pub bodies: Vec<BodyId>,
    pub plane: PlaneRef,
    #[serde(default = "yes")]
    pub merge: bool,
}

fn yes() -> bool {
    true
}
