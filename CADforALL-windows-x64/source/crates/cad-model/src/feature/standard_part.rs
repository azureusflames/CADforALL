//! Standard part feature: a table-driven screw / nut / washer / insert /
//! bearing / pin from `cad-parts`, placed on a plane or centred in a hole.

use super::common::BodyOp;
use crate::expr::Expr;
use crate::refs::{FaceRef, PlaneRef};
use serde::{Deserialize, Serialize};

pub use cad_parts::{PartKind, ThreadDisplay};

/// Missing fields deserialize to an ISO 4762 M6 × 16 screw on the Top plane.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StandardPartFeature {
    pub part: PartKind,
    /// Size designation ("M6", "608", "1/4-20").
    pub size: String,
    /// Length (screws, pins, inserts); empty = the size's default length.
    pub length: Expr,
    pub thread: ThreadDisplay,
    /// Bearings: rings + balls instead of the simplified shielded ring.
    pub detailed: bool,
    /// Placement plane (the part's insertion frame: z = 0 on the plane,
    /// +Z along its normal). Ignored when `hole` is set.
    pub plane: PlaneRef,
    /// Centre the part on this cylindrical face's axis, at its open end
    /// (through holes: the end along the axis direction; `flip` = other end).
    pub hole: Option<FaceRef>,
    /// Position in the plane (sketch x / y) or offset from the hole axis.
    pub position: [Expr; 2],
    /// Offset along +Z of the insertion frame.
    pub offset: Expr,
    /// Rotation about the part axis.
    pub rotation: Expr,
    /// Flip the part (point it the other way).
    pub flip: bool,
    pub op: BodyOp,
}

impl Default for StandardPartFeature {
    fn default() -> Self {
        let e = Expr::new;
        StandardPartFeature {
            part: PartKind::SocketHeadCapScrew,
            size: "M6".into(),
            length: e("16 mm"),
            thread: ThreadDisplay::Cosmetic,
            detailed: false,
            plane: PlaneRef::Top,
            hole: None,
            position: [e("0 mm"), e("0 mm")],
            offset: e("0 mm"),
            rotation: e("0 deg"),
            flip: false,
            op: BodyOp::default(),
        }
    }
}

impl StandardPartFeature {
    /// Feature with the default size/length of `part`.
    pub fn of(part: PartKind) -> Self {
        let spec = cad_parts::PartSpec::new(part);
        StandardPartFeature {
            part,
            size: spec.size.clone(),
            length: if part.has_length() { Expr::new(format!("{} mm", spec.length)) } else { Expr::new("") },
            ..Default::default()
        }
    }
}
