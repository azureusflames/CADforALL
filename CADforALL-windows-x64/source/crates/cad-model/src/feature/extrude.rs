use super::common::BodyOp;
use crate::expr::Expr;
use crate::refs::{FaceRef, RegionRef};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum EndCondition {
    Blind(Expr),
    /// Symmetric about the sketch plane, total depth.
    Symmetric(Expr),
    /// Up to a (planar) face, with optional offset.
    UpToFace { face: FaceRef, offset: Expr },
    /// Through all existing bodies.
    ThroughAll,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtrudeFeature {
    pub regions: Vec<RegionRef>,
    /// Planar faces to extrude (alternative/in addition to regions).
    #[serde(default)]
    pub faces: Vec<FaceRef>,
    pub end: EndCondition,
    /// Optional second direction (two-sided extrude).
    #[serde(default)]
    pub second: Option<EndCondition>,
    #[serde(default)]
    pub flip: bool,
    #[serde(default)]
    pub draft: Option<Expr>,
    pub op: BodyOp,
}
