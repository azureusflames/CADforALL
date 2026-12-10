//! Hole feature: simple / counterbore / countersink / counterdrill holes,
//! clearance (ISO 273, ASME B18.2.8) or tapped (ISO metric, UNC/UNF), at one
//! or more sketch points and/or points on planar faces (ADR "Hole feature").

use super::thread::{ThreadMode, ThreadStandard};
use crate::expr::Expr;
use crate::ids::BodyId;
use crate::refs::{FaceRef, SketchEntityRef};
use serde::{Deserialize, Serialize};

pub use cad_mech::hole::{FitClass, HolePurpose, HoleType, ScrewHead};

/// Where one hole goes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum HoleLocation {
    /// A sketch point, or the centre of a sketch circle / arc. The hole
    /// starts on the sketch plane and goes into the material.
    SketchPoint(SketchEntityRef),
    /// A point on a planar face: `x`/`y` in the face's hole frame
    /// (`regen::features::hole::face_frame`: origin = the world origin
    /// projected onto the face, axes from the world axes), so the hole
    /// follows the face when it moves along its normal.
    FacePoint { face: FaceRef, x: Expr, y: Expr },
}

/// How deep the hole goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum HoleEnd {
    /// `depth` (full diameter) plus the drill point.
    #[default]
    Blind,
    /// Until the hole leaves the material for the first time.
    UpToNext,
    ThroughAll,
}

impl HoleEnd {
    pub const ALL: [HoleEnd; 3] = [HoleEnd::Blind, HoleEnd::UpToNext, HoleEnd::ThroughAll];
    pub fn label(self) -> &'static str {
        match self {
            HoleEnd::Blind => "Blind",
            HoleEnd::UpToNext => "Up to next",
            HoleEnd::ThroughAll => "Through all",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HoleFeature {
    pub locations: Vec<HoleLocation>,
    pub hole_type: HoleType,
    pub purpose: HolePurpose,
    /// Metric coarse / fine or UNC / UNF (selects ISO 273 vs ASME B18.2.8).
    pub standard: ThreadStandard,
    /// Size designation, e.g. "M6", "M10x1", "1/4-20".
    pub size: String,
    pub fit: FitClass,
    pub head: ScrewHead,
    /// Overrides; empty = from the tables.
    pub diameter: Expr,
    pub cbore_diameter: Expr,
    pub cbore_depth: Expr,
    pub csink_diameter: Expr,
    pub csink_angle: Expr,
    pub cdrill_diameter: Expr,
    pub cdrill_depth: Expr,
    pub cdrill_angle: Expr,
    pub end: HoleEnd,
    /// Blind depth of the full diameter (without the drill point).
    pub depth: Expr,
    /// Flat bottom instead of a drill point.
    pub flat_bottom: bool,
    /// Drill point included angle.
    pub tip_angle: Expr,
    /// Thread length of tapped holes; empty = depth − 3 pitches (blind) or
    /// the full hole (up to next / through).
    pub tap_depth: Expr,
    /// Tapped holes: real thread geometry or a cosmetic thread.
    pub thread_mode: ThreadMode,
    /// Reverse the automatic direction (into the material).
    pub flip: bool,
    /// Bodies to cut (empty = every body a hole touches).
    pub targets: Vec<BodyId>,
}

impl Default for HoleFeature {
    fn default() -> Self {
        HoleFeature {
            locations: Vec::new(),
            hole_type: HoleType::Simple,
            purpose: HolePurpose::Clearance,
            standard: ThreadStandard::MetricCoarse,
            size: "M6".into(),
            fit: FitClass::Normal,
            head: ScrewHead::SocketHead,
            diameter: Expr::default(),
            cbore_diameter: Expr::default(),
            cbore_depth: Expr::default(),
            csink_diameter: Expr::default(),
            csink_angle: Expr::default(),
            cdrill_diameter: Expr::default(),
            cdrill_depth: Expr::default(),
            cdrill_angle: Expr::default(),
            end: HoleEnd::ThroughAll,
            depth: Expr::new("10 mm"),
            flat_bottom: false,
            tip_angle: Expr::new("118 deg"),
            tap_depth: Expr::default(),
            thread_mode: ThreadMode::Cosmetic,
            flip: false,
            targets: Vec::new(),
        }
    }
}
