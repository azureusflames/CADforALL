//! Mate relations coupling the primary values of two mates.

use crate::ids::{MateId, RelationId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum RelationKind {
    /// angle(b) = ratio · angle(a); both mates revolute (or cylindrical).
    Gear { ratio: f64 },
    /// distance(b) = radius · angle(a); a revolute, b slider.
    RackPinion { radius: f64 },
    /// distance(b) = pitch · angle(a) / 2π; `b` may equal `a` for a cylindrical mate.
    Screw { pitch: f64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Relation {
    pub id: RelationId,
    pub kind: RelationKind,
    pub mate_a: MateId,
    pub mate_b: MateId,
    /// Reverse the direction of the coupling.
    pub reverse: bool,
    pub suppressed: bool,
}

impl RelationKind {
    /// Coefficient k in value(b) = k · angle(a).
    pub fn coefficient(self) -> f64 {
        match self {
            RelationKind::Gear { ratio } => ratio,
            RelationKind::RackPinion { radius } => radius,
            RelationKind::Screw { pitch } => pitch / std::f64::consts::TAU,
        }
    }
    /// Whether value(b) is an angle (wrap-around residual).
    pub fn b_is_angle(self) -> bool {
        matches!(self, RelationKind::Gear { .. })
    }
}
