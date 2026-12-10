//! Direct face edits (work on any body, including imported ones).

use crate::expr::Expr;
use crate::refs::{AxisRef, FaceRef, PlaneRef};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceEditFeature {
    /// Faces to edit (all on one body).
    pub faces: Vec<FaceRef>,
    pub op: FaceEditOp,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FaceEditOp {
    /// Offset along the outward normals (positive adds material).
    Offset { distance: Expr },
    /// Rigid move: translation, then optional rotation about an axis.
    Move {
        translate: [Expr; 3],
        #[serde(default)]
        rotate: Option<(AxisRef, Expr)>,
    },
    /// Delete the faces and heal the gap by extending the neighbours.
    Delete,
    /// Put the faces onto `target`'s surface (offset along its outward normal).
    Replace { target: FaceRef, offset: Expr },
    /// Draft relative to a neutral plane (its normal = pull direction).
    Draft {
        neutral: PlaneRef,
        angle: Expr,
        #[serde(default)]
        flip: bool,
    },
}

impl FaceEditOp {
    pub fn type_name(&self) -> &'static str {
        match self {
            FaceEditOp::Offset { .. } => "Offset face",
            FaceEditOp::Move { .. } => "Move face",
            FaceEditOp::Delete => "Delete face",
            FaceEditOp::Replace { .. } => "Replace face",
            FaceEditOp::Draft { .. } => "Draft",
        }
    }
}
