//! Split for printing: cut bodies at several planes (e.g. to fit a printer's
//! bed) and optionally add alignment dowel holes on both sides of every cut
//! plus loose dowel pins.

use crate::expr::Expr;
use crate::ids::BodyId;
use serde::{Deserialize, Serialize};

/// A cut `normal·p = offset` in model coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrintCut {
    /// Plane normal (need not be unit length).
    pub normal: [f64; 3],
    pub offset: Expr,
}

/// Alignment dowels on every cut face.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DowelDef {
    /// Pin diameter.
    pub diameter: Expr,
    /// Pin length (half goes into each piece).
    pub length: Expr,
    /// Radial clearance per side: hole Ø = pin Ø + 2 × clearance, hole depth
    /// = length / 2 + clearance.
    pub clearance: Expr,
    /// Dowels per separate island of the cut (1 or 2).
    pub per_island: u32,
    /// Also create the pins as separate parts (placed in their holes).
    pub pins: bool,
}

impl Default for DowelDef {
    fn default() -> Self {
        DowelDef { diameter: Expr::new("4 mm"), length: Expr::new("12 mm"), clearance: Expr::new("0.15 mm"), per_island: 2, pins: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SplitForPrintFeature {
    pub bodies: Vec<BodyId>,
    pub cuts: Vec<PrintCut>,
    #[serde(default)]
    pub dowels: Option<DowelDef>,
}
