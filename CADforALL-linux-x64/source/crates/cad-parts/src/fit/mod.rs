//! Fit / tolerance presets and the face offset that applies them.
//!
//! A fit is applied to a pair of mating faces drawn at the same nominal
//! size: the *hole* side (bore, slot walls) and the *shaft* side (pin,
//! shaft, tab). [`removals`] turns a preset into the material removed from
//! each side, measured along the face normal into the material (positive =
//! hole grows / shaft shrinks; negative = material added, e.g. the shaft of
//! an ISO press fit). [`offset::offset_faces`] moves the faces.
//!
//! 3D-print presets give the **gap per side** (radial clearance for
//! cylinders, wall gap for slots) — the number printer calibration prints
//! test with. ISO 286 fits use the middle of both tolerance zones.

pub mod iso286;
pub mod offset;

pub use iso286::{limits, FitLimits, IsoFit};
pub use offset::offset_faces;

use serde::{Deserialize, Serialize};

/// Fit preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum FitPreset {
    /// Press fit for prints (0.0 mm gap by default).
    Press,
    /// Tight, needs force (0.1 mm).
    Tight,
    /// Snug, assembles by hand (0.15 mm).
    #[default]
    Snug,
    /// Sliding / rotating (0.25 mm).
    Sliding,
    /// Loose (0.4 mm).
    Loose,
    /// User-entered gap per side.
    Custom,
    /// ISO 286 engineering fit, computed from the nominal diameter.
    Iso(IsoFit),
}

impl FitPreset {
    pub const PRINT: [FitPreset; 5] = [FitPreset::Press, FitPreset::Tight, FitPreset::Snug, FitPreset::Sliding, FitPreset::Loose];

    /// Every preset in UI order.
    pub fn all() -> Vec<FitPreset> {
        let mut v = FitPreset::PRINT.to_vec();
        v.push(FitPreset::Custom);
        v.extend(IsoFit::ALL.into_iter().map(FitPreset::Iso));
        v
    }

    pub fn label(self) -> String {
        match self {
            FitPreset::Press => "Press (print)".into(),
            FitPreset::Tight => "Tight (print)".into(),
            FitPreset::Snug => "Snug (print)".into(),
            FitPreset::Sliding => "Sliding (print)".into(),
            FitPreset::Loose => "Loose (print)".into(),
            FitPreset::Custom => "Custom gap".into(),
            FitPreset::Iso(f) => format!("ISO {}", f.label()),
        }
    }

    pub fn keyword(self) -> String {
        match self {
            FitPreset::Press => "press".into(),
            FitPreset::Tight => "tight".into(),
            FitPreset::Snug => "snug".into(),
            FitPreset::Sliding => "sliding".into(),
            FitPreset::Loose => "loose".into(),
            FitPreset::Custom => "custom".into(),
            FitPreset::Iso(f) => f.keyword().into(),
        }
    }

    pub fn from_keyword(s: &str) -> Option<FitPreset> {
        let k = s.trim().to_ascii_lowercase();
        Some(match k.as_str() {
            "press" => FitPreset::Press,
            "tight" => FitPreset::Tight,
            "snug" => FitPreset::Snug,
            "sliding" | "slide" => FitPreset::Sliding,
            "loose" => FitPreset::Loose,
            "custom" => FitPreset::Custom,
            _ => return IsoFit::from_keyword(&k).map(FitPreset::Iso),
        })
    }

    /// Built-in gap per side of the print presets (mm); the GUI lets users
    /// replace these with their printer calibration (Settings).
    pub fn default_gap(self) -> Option<f64> {
        match self {
            FitPreset::Press => Some(0.0),
            FitPreset::Tight => Some(0.1),
            FitPreset::Snug => Some(0.15),
            FitPreset::Sliding => Some(0.25),
            FitPreset::Loose => Some(0.4),
            FitPreset::Custom => Some(0.2),
            FitPreset::Iso(_) => None,
        }
    }

    pub fn is_iso(self) -> bool {
        matches!(self, FitPreset::Iso(_))
    }
}

/// Which side gets the clearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum FitSide {
    /// The hole / slot grows.
    #[default]
    Hole,
    /// The shaft / tab shrinks.
    Shaft,
    /// Half each (ISO fits: each side its own tolerance zone).
    Split,
}

impl FitSide {
    pub const ALL: [FitSide; 3] = [FitSide::Hole, FitSide::Shaft, FitSide::Split];
    pub fn label(self) -> &'static str {
        match self {
            FitSide::Hole => "Hole grows",
            FitSide::Shaft => "Shaft shrinks",
            FitSide::Split => "Split (both)",
        }
    }
    pub fn keyword(self) -> &'static str {
        match self {
            FitSide::Hole => "hole",
            FitSide::Shaft => "shaft",
            FitSide::Split => "split",
        }
    }
    pub fn from_keyword(s: &str) -> Option<FitSide> {
        FitSide::ALL.into_iter().find(|f| f.keyword().eq_ignore_ascii_case(s.trim()))
    }
}

/// Material removed from the hole faces and the shaft faces (mm, along the
/// face normal into the material). `gap` is the gap per side for print
/// presets; `nominal` the diameter for ISO fits.
pub fn removals(preset: FitPreset, gap: f64, side: FitSide, nominal: Option<f64>) -> Result<(f64, f64), String> {
    let (hole_mid, shaft_mid) = match preset {
        FitPreset::Iso(f) => {
            let d = nominal.ok_or("ISO fits need a cylindrical face to read the nominal diameter")?;
            let l = limits(f, d).ok_or_else(|| format!("ISO 286 tables cover 0 < Ø ≤ 500 mm (got Ø{d:.3})"))?;
            l.mid()
        }
        _ => {
            if !gap.is_finite() || gap.abs() > 10.0 {
                return Err(format!("gap {gap} mm out of range (±10 mm)"));
            }
            return Ok(match side {
                FitSide::Hole => (gap, 0.0),
                FitSide::Shaft => (0.0, gap),
                FitSide::Split => (gap / 2.0, gap / 2.0),
            });
        }
    };
    // Radial clearance = (hole_mid − shaft_mid) / 2.
    let c = (hole_mid - shaft_mid) / 2.0;
    Ok(match side {
        FitSide::Split => (hole_mid / 2.0, -shaft_mid / 2.0),
        FitSide::Hole => (c, 0.0),
        FitSide::Shaft => (0.0, c),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_presets_split_the_gap() {
        assert_eq!(removals(FitPreset::Snug, 0.15, FitSide::Hole, None).unwrap(), (0.15, 0.0));
        assert_eq!(removals(FitPreset::Snug, 0.15, FitSide::Shaft, None).unwrap(), (0.0, 0.15));
        let (h, s) = removals(FitPreset::Loose, 0.4, FitSide::Split, None).unwrap();
        assert!((h - 0.2).abs() < 1e-12 && (s - 0.2).abs() < 1e-12);
    }

    #[test]
    fn iso_split_uses_both_zones() {
        // 10 H7/g6: hole mid +0.0075, shaft mid (−0.005 − 0.014)/2 = −0.0095.
        let (h, s) = removals(FitPreset::Iso(IsoFit::H7g6), 0.0, FitSide::Split, Some(10.0)).unwrap();
        assert!((h - 0.00375).abs() < 1e-12, "{h}");
        assert!((s - 0.00475).abs() < 1e-12, "{s}");
        // Press fit: the shaft gets bigger (negative removal).
        let (_, s) = removals(FitPreset::Iso(IsoFit::H7p6), 0.0, FitSide::Split, Some(10.0)).unwrap();
        assert!(s < 0.0);
        assert!(removals(FitPreset::Iso(IsoFit::H7p6), 0.0, FitSide::Split, None).is_err());
    }

    #[test]
    fn keywords_roundtrip() {
        for p in FitPreset::all() {
            assert_eq!(FitPreset::from_keyword(&p.keyword()), Some(p));
        }
    }
}
