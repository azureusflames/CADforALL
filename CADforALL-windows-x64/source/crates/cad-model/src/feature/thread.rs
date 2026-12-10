//! Thread feature on a cylindrical face (shaft or hole).

use crate::expr::Expr;
use crate::refs::FaceRef;
use serde::{Deserialize, Serialize};

pub use cad_mech::{Hand, ThreadStandard};

/// Thread profile family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ThreadProfile {
    /// 60° V (ISO metric, UNC, UNF).
    #[default]
    Iso60,
    Trapezoidal,
    Acme,
    Square,
    /// Uses `angle` and `depth`.
    Custom,
}

impl ThreadProfile {
    pub const ALL: [ThreadProfile; 5] =
        [ThreadProfile::Iso60, ThreadProfile::Trapezoidal, ThreadProfile::Acme, ThreadProfile::Square, ThreadProfile::Custom];
    pub fn label(self) -> &'static str {
        match self {
            ThreadProfile::Iso60 => "60° V",
            ThreadProfile::Trapezoidal => "Trapezoidal 30°",
            ThreadProfile::Acme => "ACME 29°",
            ThreadProfile::Square => "Square",
            ThreadProfile::Custom => "Custom",
        }
    }
}

/// Real helical geometry, or only an annotation (no geometry change).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ThreadMode {
    #[default]
    Modeled,
    Cosmetic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ThreadLength {
    /// The whole cylindrical face.
    Full,
    Blind(Expr),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThreadFeature {
    /// The cylindrical face (shaft = external, hole = internal).
    pub face: Option<FaceRef>,
    pub standard: ThreadStandard,
    /// Size designation ("M8", "1/4-20"); empty = closest to the face.
    pub size: String,
    /// Pitch override (empty = from the size; required for Custom).
    pub pitch: Expr,
    pub profile: ThreadProfile,
    /// Custom profile: included flank angle and thread depth.
    pub angle: Expr,
    pub depth: Expr,
    pub length: ThreadLength,
    /// None = from the face orientation (hole → internal).
    pub internal: Option<bool>,
    pub hand: Hand,
    pub starts: Expr,
    pub mode: ThreadMode,
    /// Start at the other end of the face.
    pub flip: bool,
    /// 45° chamfer at free ends.
    pub chamfer: bool,
    /// Run-out length where the thread ends inside the face: empty = 1.5
    /// pitches (smooth groove fade-out), 0 = abrupt end.
    pub runout: Expr,
}

impl Default for ThreadFeature {
    fn default() -> Self {
        ThreadFeature {
            face: None,
            standard: ThreadStandard::MetricCoarse,
            size: String::new(),
            pitch: Expr::default(),
            profile: ThreadProfile::Iso60,
            angle: Expr::new("60 deg"),
            depth: Expr::default(),
            length: ThreadLength::Full,
            internal: None,
            hand: Hand::Right,
            starts: Expr::new("1"),
            mode: ThreadMode::Modeled,
            flip: false,
            chamfer: false,
            runout: Expr::default(),
        }
    }
}
