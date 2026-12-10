//! ISO 286-1/-2 limits for the fits offered by the Fit feature
//! (H7/g6, H7/h6, H7/p6, H11/c11), nominal sizes up to 500 mm.
//!
//! Source: ISO 286-1:2010 table 1 (standard tolerance grades IT6, IT7,
//! IT11) and ISO 286-2:2010 tables for the fundamental deviations of shafts
//! g, h, p, c (values in µm, as reproduced in engineering handbooks).

use serde::{Deserialize, Serialize};

/// Upper bounds of the nominal size ranges (mm, "over … up to and including").
const RANGES: [f64; 13] = [3.0, 6.0, 10.0, 18.0, 30.0, 50.0, 80.0, 120.0, 180.0, 250.0, 315.0, 400.0, 500.0];
const IT6: [f64; 13] = [6.0, 8.0, 9.0, 11.0, 13.0, 16.0, 19.0, 22.0, 25.0, 29.0, 32.0, 36.0, 40.0];
const IT7: [f64; 13] = [10.0, 12.0, 15.0, 18.0, 21.0, 25.0, 30.0, 35.0, 40.0, 46.0, 52.0, 57.0, 63.0];
const IT11: [f64; 13] = [60.0, 75.0, 90.0, 110.0, 130.0, 160.0, 190.0, 220.0, 250.0, 290.0, 320.0, 360.0, 400.0];
/// g: upper deviation es.
const G_ES: [f64; 13] = [-2.0, -4.0, -5.0, -6.0, -7.0, -9.0, -10.0, -12.0, -14.0, -15.0, -17.0, -18.0, -20.0];
/// p: lower deviation ei.
const P_EI: [f64; 13] = [6.0, 12.0, 15.0, 18.0, 22.0, 26.0, 32.0, 37.0, 43.0, 50.0, 56.0, 62.0, 68.0];
/// c: upper deviation es on the finer sub-ranges (upper bound, es).
const C_ES: [(f64, f64); 21] = [
    (3.0, -60.0), (6.0, -70.0), (10.0, -80.0), (18.0, -95.0), (30.0, -110.0), (40.0, -120.0), (50.0, -130.0),
    (65.0, -140.0), (80.0, -150.0), (100.0, -170.0), (120.0, -180.0), (140.0, -200.0), (160.0, -210.0),
    (180.0, -230.0), (200.0, -240.0), (225.0, -260.0), (250.0, -280.0), (280.0, -300.0), (315.0, -330.0),
    (355.0, -360.0), (400.0, -400.0),
];
const C_ES_TAIL: [(f64, f64); 2] = [(450.0, -440.0), (500.0, -480.0)];

/// The ISO fits offered (hole-basis system).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IsoFit {
    /// H7/g6 — sliding (precision running) clearance fit.
    H7g6,
    /// H7/h6 — locational clearance (slide by hand when lubricated).
    H7h6,
    /// H7/p6 — locational interference (press fit).
    H7p6,
    /// H11/c11 — loose running fit.
    H11c11,
}

impl IsoFit {
    pub const ALL: [IsoFit; 4] = [IsoFit::H7g6, IsoFit::H7h6, IsoFit::H7p6, IsoFit::H11c11];
    pub fn label(self) -> &'static str {
        match self {
            IsoFit::H7g6 => "H7/g6 (sliding)",
            IsoFit::H7h6 => "H7/h6 (locational clearance)",
            IsoFit::H7p6 => "H7/p6 (press)",
            IsoFit::H11c11 => "H11/c11 (loose running)",
        }
    }
    pub fn keyword(self) -> &'static str {
        match self {
            IsoFit::H7g6 => "H7/g6",
            IsoFit::H7h6 => "H7/h6",
            IsoFit::H7p6 => "H7/p6",
            IsoFit::H11c11 => "H11/c11",
        }
    }
    pub fn from_keyword(s: &str) -> Option<IsoFit> {
        let k = s.to_ascii_lowercase().replace([' ', '/', '_', '-'], "");
        IsoFit::ALL.into_iter().find(|f| f.keyword().to_ascii_lowercase().replace('/', "") == k)
    }
}

/// Limit deviations (mm) of hole and shaft for a nominal size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitLimits {
    /// Hole: lower EI and upper ES deviation.
    pub hole: (f64, f64),
    /// Shaft: lower ei and upper es deviation.
    pub shaft: (f64, f64),
}

impl FitLimits {
    /// Mid-tolerance deviations (hole, shaft) in mm.
    pub fn mid(&self) -> (f64, f64) {
        ((self.hole.0 + self.hole.1) / 2.0, (self.shaft.0 + self.shaft.1) / 2.0)
    }
    /// Smallest and largest diametral clearance (negative = interference).
    pub fn clearance_range(&self) -> (f64, f64) {
        (self.hole.0 - self.shaft.1, self.hole.1 - self.shaft.0)
    }
}

fn range_index(d: f64) -> Option<usize> {
    if d.is_nan() || d <= 0.0 {
        return None;
    }
    RANGES.iter().position(|&hi| d <= hi + 1e-9)
}

/// Limits of `fit` at nominal Ø `d` mm (None outside 0 < d ≤ 500).
pub fn limits(fit: IsoFit, d: f64) -> Option<FitLimits> {
    let i = range_index(d)?;
    let um = 1e-3;
    Some(match fit {
        IsoFit::H7g6 => FitLimits { hole: (0.0, IT7[i] * um), shaft: ((G_ES[i] - IT6[i]) * um, G_ES[i] * um) },
        IsoFit::H7h6 => FitLimits { hole: (0.0, IT7[i] * um), shaft: (-IT6[i] * um, 0.0) },
        IsoFit::H7p6 => FitLimits { hole: (0.0, IT7[i] * um), shaft: (P_EI[i] * um, (P_EI[i] + IT6[i]) * um) },
        IsoFit::H11c11 => {
            let es = C_ES.iter().chain(C_ES_TAIL.iter()).find(|(hi, _)| d <= hi + 1e-9).map(|x| x.1)?;
            FitLimits { hole: (0.0, IT11[i] * um), shaft: ((es - IT11[i]) * um, es * um) }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn handbook_values() {
        // 25 H7/g6: hole +0/+0.021, shaft −0.007/−0.020.
        let l = limits(IsoFit::H7g6, 25.0).unwrap();
        assert!(close(l.hole.1, 0.021) && close(l.shaft.1, -0.007) && close(l.shaft.0, -0.020));
        // 10 H7/p6: shaft +0.015/+0.024 (10 is in "over 6 up to 10").
        let l = limits(IsoFit::H7p6, 10.0).unwrap();
        assert!(close(l.shaft.0, 0.015) && close(l.shaft.1, 0.024));
        assert!(l.clearance_range().1 < 0.0 + 0.001, "press fit has (almost) no clearance");
        // 40 H11/c11: shaft −0.120/−0.280, hole +0.160.
        let l = limits(IsoFit::H11c11, 40.0).unwrap();
        assert!(close(l.shaft.1, -0.120) && close(l.shaft.0, -0.280) && close(l.hole.1, 0.160));
        // 8 H7/h6: hole +0.015, shaft −0.009.
        let l = limits(IsoFit::H7h6, 8.0).unwrap();
        assert!(close(l.hole.1, 0.015) && close(l.shaft.0, -0.009));
        assert!(limits(IsoFit::H7h6, 600.0).is_none());
    }

    #[test]
    fn keywords() {
        assert_eq!(IsoFit::from_keyword("h7/g6"), Some(IsoFit::H7g6));
        assert_eq!(IsoFit::from_keyword("H11c11"), Some(IsoFit::H11c11));
    }
}
