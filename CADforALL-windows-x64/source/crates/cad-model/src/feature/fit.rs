//! Fit feature: offsets mating cylindrical / planar faces by a fit preset
//! (3D-print clearance or ISO 286 fit).

use crate::expr::Expr;
use crate::refs::FaceRef;
use serde::{Deserialize, Serialize};

pub use cad_parts::{FitPreset, FitSide, IsoFit};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FitFeature {
    /// Faces of the hole / bore / slot side.
    pub hole_faces: Vec<FaceRef>,
    /// Faces of the pin / shaft / tab side.
    pub shaft_faces: Vec<FaceRef>,
    pub preset: FitPreset,
    /// Gap per side for print presets and Custom (the GUI fills it from the
    /// printer calibration in Settings). Ignored by ISO fits.
    pub gap: Expr,
    pub side: FitSide,
}

impl Default for FitFeature {
    fn default() -> Self {
        FitFeature { hole_faces: Vec::new(), shaft_faces: Vec::new(), preset: FitPreset::Snug, gap: Expr::new("0.15 mm"), side: FitSide::Hole }
    }
}
