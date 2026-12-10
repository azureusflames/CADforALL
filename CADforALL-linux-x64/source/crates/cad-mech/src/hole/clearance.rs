//! Clearance holes for bolts and screws.
//!
//! * Metric: ISO 273 (fine / medium / coarse series), M1.6–M30.
//! * Inch: ASME B18.2.8 (close / normal / loose fit), #2–1".
//!
//! Rows are keyed by the nominal (major) screw diameter in mm, so metric
//! coarse and fine threads of the same diameter share one row, and so do
//! UNC/UNF sizes.

use serde::{Deserialize, Serialize};

/// Fit class of a clearance hole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum FitClass {
    /// ISO 273 fine series / ASME close fit.
    Close,
    /// ISO 273 medium series / ASME normal fit.
    #[default]
    Normal,
    /// ISO 273 coarse series / ASME loose fit.
    Loose,
}

impl FitClass {
    pub const ALL: [FitClass; 3] = [FitClass::Close, FitClass::Normal, FitClass::Loose];
    pub fn label(self) -> &'static str {
        match self {
            FitClass::Close => "Close",
            FitClass::Normal => "Normal",
            FitClass::Loose => "Loose",
        }
    }
    pub fn keyword(self) -> &'static str {
        match self {
            FitClass::Close => "close",
            FitClass::Normal => "normal",
            FitClass::Loose => "loose",
        }
    }
    pub fn from_keyword(s: &str) -> Option<FitClass> {
        match s.trim().to_ascii_lowercase().as_str() {
            "close" | "fine" => Some(FitClass::Close),
            "normal" | "medium" => Some(FitClass::Normal),
            "loose" | "coarse" => Some(FitClass::Loose),
            _ => None,
        }
    }
}

/// One clearance-hole row: nominal diameter and hole diameters (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClearanceRow {
    pub nominal: f64,
    pub close: f64,
    pub normal: f64,
    pub loose: f64,
}

impl ClearanceRow {
    pub fn diameter(&self, fit: FitClass) -> f64 {
        match fit {
            FitClass::Close => self.close,
            FitClass::Normal => self.normal,
            FitClass::Loose => self.loose,
        }
    }
}

/// ISO 273: (d, fine, medium, coarse) in mm.
const ISO_273: [(f64, f64, f64, f64); 19] = [
    (1.6, 1.7, 1.8, 2.0),
    (2.0, 2.2, 2.4, 2.6),
    (2.5, 2.7, 2.9, 3.1),
    (3.0, 3.2, 3.4, 3.6),
    (3.5, 3.7, 3.9, 4.2),
    (4.0, 4.3, 4.5, 4.8),
    (5.0, 5.3, 5.5, 5.8),
    (6.0, 6.4, 6.6, 7.0),
    (8.0, 8.4, 9.0, 10.0),
    (10.0, 10.5, 11.0, 12.0),
    (12.0, 13.0, 13.5, 14.5),
    (14.0, 15.0, 15.5, 16.5),
    (16.0, 17.0, 17.5, 18.5),
    (18.0, 19.0, 20.0, 21.0),
    (20.0, 21.0, 22.0, 24.0),
    (22.0, 23.0, 24.0, 26.0),
    (24.0, 25.0, 26.0, 28.0),
    (27.0, 28.0, 30.0, 32.0),
    (30.0, 31.0, 33.0, 35.0),
];

/// ASME B18.2.8: (d, close, normal, loose) in inches.
const ASME_B18_2_8: [(f64, f64, f64, f64); 18] = [
    (0.086, 0.094, 0.104, 0.116),
    (0.112, 0.120, 0.128, 0.140),
    (0.125, 0.133, 0.141, 0.154),
    (0.138, 0.147, 0.161, 0.180),
    (0.164, 0.173, 0.191, 0.199),
    (0.190, 0.199, 0.221, 0.228),
    (0.216, 0.228, 0.234, 0.250),
    (0.250, 0.257, 0.281, 0.302),
    (0.3125, 0.323, 0.344, 0.368),
    (0.375, 0.386, 0.406, 0.438),
    (0.4375, 0.453, 0.469, 0.500),
    (0.500, 0.516, 0.531, 0.562),
    (0.5625, 0.578, 0.594, 0.625),
    (0.625, 0.656, 0.688, 0.750),
    (0.750, 0.781, 0.812, 0.875),
    (0.875, 0.906, 0.938, 1.000),
    (1.000, 1.031, 1.062, 1.125),
    (1.125, 1.156, 1.188, 1.250),
];

fn find(rows: impl Iterator<Item = ClearanceRow>, nominal: f64) -> Option<ClearanceRow> {
    rows.into_iter().find(|r| (r.nominal - nominal).abs() < 0.02)
}

/// ISO 273 row for a metric nominal diameter (mm).
pub fn iso_273(nominal: f64) -> Option<ClearanceRow> {
    find(ISO_273.iter().map(|&(d, c, n, l)| ClearanceRow { nominal: d, close: c, normal: n, loose: l }), nominal)
}

/// ASME B18.2.8 row for an inch screw, nominal diameter given in mm.
pub fn asme_b18_2_8(nominal_mm: f64) -> Option<ClearanceRow> {
    let mm = |x: f64| x * 25.4;
    find(ASME_B18_2_8.iter().map(|&(d, c, n, l)| ClearanceRow { nominal: mm(d), close: mm(c), normal: mm(n), loose: mm(l) }), nominal_mm)
}

/// Clearance-hole diameter (mm) for a screw of nominal diameter `nominal`
/// (mm); `inch` selects ASME B18.2.8 instead of ISO 273.
pub fn clearance_diameter(nominal: f64, fit: FitClass, inch: bool) -> Option<f64> {
    let row = if inch { asme_b18_2_8(nominal) } else { iso_273(nominal) };
    row.map(|r| r.diameter(fit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_273_medium_series() {
        assert_eq!(clearance_diameter(3.0, FitClass::Normal, false), Some(3.4));
        assert_eq!(clearance_diameter(6.0, FitClass::Normal, false), Some(6.6));
        assert_eq!(clearance_diameter(10.0, FitClass::Normal, false), Some(11.0));
        assert_eq!(clearance_diameter(8.0, FitClass::Close, false), Some(8.4));
        assert_eq!(clearance_diameter(20.0, FitClass::Loose, false), Some(24.0));
        assert_eq!(clearance_diameter(7.0, FitClass::Normal, false), None);
    }

    #[test]
    fn asme_quarter_inch() {
        let d = clearance_diameter(6.35, FitClass::Normal, true).unwrap();
        assert!((d - 0.281 * 25.4).abs() < 1e-9);
        assert!(clearance_diameter(6.35, FitClass::Close, true).unwrap() < d);
    }

    #[test]
    fn every_row_is_ordered() {
        for r in ISO_273.iter().chain(ASME_B18_2_8.iter()) {
            assert!(r.0 < r.1 && r.1 < r.2 && r.2 < r.3, "{r:?}");
        }
    }
}
