//! A placed occurrence of a part or sub-assembly.

use crate::ids::{InstanceId, PartRef};
use cad_core::DMat4;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub id: InstanceId,
    pub name: String,
    pub part: PartRef,
    /// Part-local → assembly-world rigid transform.
    pub transform: DMat4,
    /// Fixed instances are never moved by the solver.
    pub fixed: bool,
    /// Suppressed instances are ignored everywhere (solver, BOM, interference).
    pub suppressed: bool,
    /// Hidden only affects display.
    pub hidden: bool,
}

impl Instance {
    pub fn new(id: InstanceId, name: impl Into<String>, part: PartRef, transform: DMat4) -> Self {
        Instance { id, name: name.into(), part, transform, fixed: false, suppressed: false, hidden: false }
    }
}
