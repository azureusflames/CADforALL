//! Mates between two mate connectors (Onshape mate set).

use crate::frame::Frame;
use crate::ids::{ConnectorId, MateId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MateKind {
    /// All 6 DOF removed.
    Fastened,
    /// Rotation about the common z axis (1 DOF).
    Revolute,
    /// Translation along the common z axis (1 DOF).
    Slider,
    /// Rotation about and translation along z (2 DOF).
    Cylindrical,
    /// Origin of A stays in B's xy plane, z axes aligned (3 DOF).
    Planar,
    /// Origins coincide (3 rotational DOF).
    Ball,
    /// A's origin moves along B's x axis (the slot) and rotates about z (2 DOF).
    PinSlot,
    /// z axes parallel (4 DOF).
    Parallel,
    /// Approximation: A's origin lies on B's xy plane (5 DOF).
    Tangent,
}

/// Which scalar a mate's primary degree of freedom measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueKind {
    Angle,
    Distance,
}

impl MateKind {
    /// Primary value used for limits, drives and animation.
    pub fn primary_value(self) -> Option<ValueKind> {
        match self {
            MateKind::Revolute => Some(ValueKind::Angle),
            MateKind::Slider | MateKind::Cylindrical | MateKind::PinSlot => Some(ValueKind::Distance),
            _ => None,
        }
    }
    /// Degrees of freedom left between the two connectors.
    pub fn nominal_dof(self) -> usize {
        match self {
            MateKind::Fastened => 0,
            MateKind::Revolute | MateKind::Slider => 1,
            MateKind::Cylindrical | MateKind::PinSlot => 2,
            MateKind::Planar | MateKind::Ball => 3,
            MateKind::Parallel => 4,
            MateKind::Tangent => 5,
        }
    }
}

/// Offsets applied to connector B before constraining.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MateOffset {
    /// Along B's (flipped) z axis, mm.
    pub distance: f64,
    /// About B's z axis, radians.
    pub angle: f64,
}

/// Range for the primary value (radians or mm).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MateLimits {
    pub min: f64,
    pub max: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mate {
    pub id: MateId,
    pub name: String,
    pub kind: MateKind,
    pub a: ConnectorId,
    pub b: ConnectorId,
    pub offset: MateOffset,
    /// Reverse the primary axis of B.
    pub flip: bool,
    /// Rotate B's secondary axis by quarter turns (0..=3).
    pub reorient: u8,
    pub limits: Option<MateLimits>,
    pub suppressed: bool,
}

impl Mate {
    pub fn new(id: MateId, kind: MateKind, a: ConnectorId, b: ConnectorId) -> Self {
        Mate {
            id,
            name: format!("{kind:?} {}", id.0),
            kind,
            a,
            b,
            offset: MateOffset::default(),
            flip: false,
            reorient: 0,
            limits: None,
            suppressed: false,
        }
    }
    /// Effective B frame (local to B's instance) after flip, reorient and offsets.
    pub fn modified_b(&self, b_local: &Frame) -> Frame {
        let f = if self.flip { b_local.flipped() } else { *b_local };
        let turn = (self.reorient % 4) as f64 * std::f64::consts::FRAC_PI_2;
        f.rotated_about_z(turn + self.offset.angle).translated_along_z(self.offset.distance)
    }
}
