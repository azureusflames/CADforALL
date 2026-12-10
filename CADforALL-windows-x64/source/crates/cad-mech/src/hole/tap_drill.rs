//! Tap-drill diameters for tapped holes.
//!
//! Metric coarse: the usual drill sizes (≈ D − P, ISO 2306 recommendations);
//! metric fine: D − P rounded to 0.05 mm; UNC/UNF: the standard number /
//! letter / fractional drills for ~75 % thread engagement.

use crate::thread::{ThreadSize, ThreadStandard};

/// Metric coarse (nominal d, drill).
const METRIC_COARSE: [(f64, f64); 19] = [
    (1.6, 1.25),
    (2.0, 1.6),
    (2.5, 2.05),
    (3.0, 2.5),
    (3.5, 2.9),
    (4.0, 3.3),
    (5.0, 4.2),
    (6.0, 5.0),
    (8.0, 6.8),
    (10.0, 8.5),
    (12.0, 10.2),
    (14.0, 12.0),
    (16.0, 14.0),
    (18.0, 15.5),
    (20.0, 17.5),
    (22.0, 19.5),
    (24.0, 21.0),
    (27.0, 24.0),
    (30.0, 26.5),
];

/// UNC (designation, drill in inches).
const UNC: [(&str, f64); 16] = [
    ("#4-40", 0.0890),
    ("#5-40", 0.1015),
    ("#6-32", 0.1065),
    ("#8-32", 0.1360),
    ("#10-24", 0.1495),
    ("#12-24", 0.1770),
    ("1/4-20", 0.2010),
    ("5/16-18", 0.2570),
    ("3/8-16", 0.3125),
    ("7/16-14", 0.3680),
    ("1/2-13", 0.4219),
    ("9/16-12", 0.4844),
    ("5/8-11", 0.5312),
    ("3/4-10", 0.6562),
    ("7/8-9", 0.7656),
    ("1-8", 0.8750),
];

/// UNF (designation, drill in inches).
const UNF: [(&str, f64); 16] = [
    ("#4-48", 0.0935),
    ("#5-44", 0.1040),
    ("#6-40", 0.1130),
    ("#8-36", 0.1360),
    ("#10-32", 0.1590),
    ("#12-28", 0.1820),
    ("1/4-28", 0.2130),
    ("5/16-24", 0.2720),
    ("3/8-24", 0.3320),
    ("7/16-20", 0.3906),
    ("1/2-20", 0.4531),
    ("9/16-18", 0.5156),
    ("5/8-18", 0.5781),
    ("3/4-16", 0.6875),
    ("7/8-14", 0.8125),
    ("1-12", 0.9219),
];

/// Tap-drill diameter (mm) for a thread size.
pub fn tap_drill(std: ThreadStandard, size: &ThreadSize) -> f64 {
    let table = match std {
        ThreadStandard::MetricCoarse => METRIC_COARSE.iter().find(|r| (r.0 - size.major).abs() < 1e-6).map(|r| r.1),
        ThreadStandard::Unc => UNC.iter().find(|r| r.0 == size.name).map(|r| r.1 * 25.4),
        ThreadStandard::Unf => UNF.iter().find(|r| r.0 == size.name).map(|r| r.1 * 25.4),
        _ => None,
    };
    table.unwrap_or_else(|| ((size.major - size.pitch) * 20.0).round() / 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::thread::find_size;

    #[test]
    fn common_sizes() {
        let m6 = find_size(ThreadStandard::MetricCoarse, "M6").unwrap();
        assert_eq!(tap_drill(ThreadStandard::MetricCoarse, &m6), 5.0);
        let m10f = find_size(ThreadStandard::MetricFine, "M10x1").unwrap();
        assert!((tap_drill(ThreadStandard::MetricFine, &m10f) - 9.0).abs() < 1e-9);
        let q = find_size(ThreadStandard::Unc, "1/4-20").unwrap();
        assert!((tap_drill(ThreadStandard::Unc, &q) - 5.1054).abs() < 1e-3);
    }

    #[test]
    fn drill_is_between_minor_and_major() {
        for std in [ThreadStandard::MetricCoarse, ThreadStandard::MetricFine, ThreadStandard::Unc, ThreadStandard::Unf] {
            for s in crate::thread::sizes(std) {
                let d = tap_drill(std, &s);
                assert!(d > s.minor_internal() - 0.15 * s.pitch && d < s.major, "{} {d}", s.name);
            }
        }
    }
}
