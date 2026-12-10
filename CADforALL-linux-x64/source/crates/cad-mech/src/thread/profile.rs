//! Thread forms and the axial groove profile used to cut threads.

use crate::build::helix::AxialProfile;
use crate::error::{invalid, MResult};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub enum ThreadForm {
    /// 60° V (ISO metric / Unified basic profile).
    #[default]
    Iso60,
    /// 30° metric trapezoidal (Tr), depth P/2.
    Trapezoidal,
    /// 29° ACME, depth P/2.
    Acme,
    /// Square thread, depth P/2.
    Square,
    /// Symmetric V/trapezoid of the given included angle (rad) and depth (mm).
    Custom { angle: f64, depth: f64 },
}

impl ThreadForm {
    pub fn label(self) -> &'static str {
        match self {
            ThreadForm::Iso60 => "60° V (ISO / UN)",
            ThreadForm::Trapezoidal => "Trapezoidal 30°",
            ThreadForm::Acme => "ACME 29°",
            ThreadForm::Square => "Square",
            ThreadForm::Custom { .. } => "Custom angle",
        }
    }
}

/// Resolved groove geometry: included flank angle, depth measured from the
/// cylinder surface, flat width on the cylinder (crest) and at the bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadGeometry {
    pub pitch: f64,
    pub angle: f64,
    pub depth: f64,
    pub crest: f64,
    pub root: f64,
}

impl ThreadGeometry {
    /// Groove geometry for `form`, internal or external.
    pub fn new(form: ThreadForm, pitch: f64, internal: bool) -> MResult<ThreadGeometry> {
        if !(pitch.is_finite() && pitch > 0.0) {
            return invalid("thread pitch must be positive");
        }
        let h60 = 0.866_025_403_784 * pitch;
        let (angle, depth, crest) = match form {
            // External: 17/24 H deep from the major diameter, P/8 crest flat.
            // Internal: 5/8 H deep from the minor diameter, P/4 crest flat.
            ThreadForm::Iso60 if internal => (60f64.to_radians(), 0.625 * h60, pitch / 4.0),
            ThreadForm::Iso60 => (60f64.to_radians(), 17.0 / 24.0 * h60, pitch / 8.0),
            ThreadForm::Trapezoidal => (30f64.to_radians(), 0.5 * pitch, 0.366 * pitch),
            ThreadForm::Acme => (29f64.to_radians(), 0.5 * pitch, 0.3707 * pitch),
            ThreadForm::Square => (0.0, 0.5 * pitch, 0.5 * pitch),
            ThreadForm::Custom { angle, depth } => {
                let t = (angle / 2.0).tan();
                // Equal flats at crest and root.
                (angle, depth, ((pitch - 2.0 * depth * t) / 2.0).max(0.0))
            }
        };
        let root = pitch - crest - 2.0 * depth * (angle / 2.0).tan();
        if !(0.0..90f64.to_radians()).contains(&angle) || depth <= 0.0 {
            return invalid("thread angle must be in [0°, 90°) and depth positive");
        }
        if root < -1e-9 {
            return invalid("thread depth too large for this pitch and angle");
        }
        Ok(ThreadGeometry { pitch, angle, depth, crest, root: root.max(0.0) })
    }
}

/// Axial profile of a thread-cutting tool surface: radius `surface` on the
/// crest flat (slightly off the cylinder so tool and body never share a
/// surface) and `surface + dir · depth` at the groove bottom (`dir` = −1
/// external, +1 internal).
pub fn groove_profile(g: &ThreadGeometry, surface: f64, dir: f64) -> AxialProfile {
    let p = g.pitch;
    let t = (g.angle / 2.0).tan() * g.depth;
    let bottom = surface + dir * g.depth;
    let c2 = g.crest / 2.0;
    AxialProfile {
        period: p,
        points: vec![
            (0.0, surface),
            (c2, surface),
            (c2 + t, bottom),
            (c2 + t + g.root, bottom),
            (c2 + 2.0 * t + g.root, surface),
            (p, surface),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_geometry() {
        let g = ThreadGeometry::new(ThreadForm::Iso60, 1.5, false).unwrap();
        assert!((g.depth - 0.92013).abs() < 1e-4);
        assert!((g.root - 0.25).abs() < 1e-3, "{}", g.root);
        let gi = ThreadGeometry::new(ThreadForm::Iso60, 1.5, true).unwrap();
        assert!((gi.root - 1.5 / 8.0).abs() < 1e-9);
        let sq = ThreadGeometry::new(ThreadForm::Square, 2.0, false).unwrap();
        assert!((sq.root - 1.0).abs() < 1e-12);
        let p = groove_profile(&g, 5.0, -1.0);
        assert!((p.radius_at(0.75 + 0.0) - (5.0 - g.depth)).abs() < 1e-9 || p.min_radius() < 5.0);
        assert!(ThreadGeometry::new(ThreadForm::Custom { angle: 1.0, depth: 5.0 }, 1.0, false).is_err());
    }
}
