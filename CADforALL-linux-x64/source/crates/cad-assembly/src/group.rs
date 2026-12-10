//! Rigid groups: instances that move together as one body.

use crate::ids::{GroupId, InstanceId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: GroupId,
    pub name: String,
    pub instances: Vec<InstanceId>,
    pub suppressed: bool,
}
