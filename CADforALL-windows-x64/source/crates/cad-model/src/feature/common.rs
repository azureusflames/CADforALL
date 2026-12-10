//! Options shared by solid-creating features.

use crate::ids::BodyId;
use serde::{Deserialize, Serialize};

/// How a feature's new material combines with existing bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum OpKind {
    /// Create new bodies.
    #[default]
    New,
    /// Union with target bodies.
    Add,
    /// Subtract from target bodies.
    Remove,
    /// Intersect with target bodies.
    Intersect,
}

impl OpKind {
    pub const ALL: [OpKind; 4] = [OpKind::New, OpKind::Add, OpKind::Remove, OpKind::Intersect];
    pub fn label(self) -> &'static str {
        match self {
            OpKind::New => "New",
            OpKind::Add => "Add",
            OpKind::Remove => "Remove",
            OpKind::Intersect => "Intersect",
        }
    }
}

/// Operation + optional explicit target bodies (empty = all bodies the tool touches).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct BodyOp {
    pub kind: OpKind,
    #[serde(default)]
    pub targets: Vec<BodyId>,
}

impl BodyOp {
    pub fn new(kind: OpKind) -> Self {
        BodyOp { kind, targets: Vec::new() }
    }
}
