//! ISO metric (coarse / fine) and Unified (UNC / UNF) thread sizes.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ThreadStandard {
    #[default]
    MetricCoarse,
    MetricFine,
    Unc,
    Unf,
    /// User-given diameter / pitch / form.
    Custom,
}

impl ThreadStandard {
    pub const ALL: [ThreadStandard; 5] =
        [ThreadStandard::MetricCoarse, ThreadStandard::MetricFine, ThreadStandard::Unc, ThreadStandard::Unf, ThreadStandard::Custom];
    pub fn label(self) -> &'static str {
        match self {
            ThreadStandard::MetricCoarse => "ISO metric coarse",
            ThreadStandard::MetricFine => "ISO metric fine",
            ThreadStandard::Unc => "UNC",
            ThreadStandard::Unf => "UNF",
            ThreadStandard::Custom => "Custom",
        }
    }
    pub fn keyword(self) -> &'static str {
        match self {
            ThreadStandard::MetricCoarse => "metric",
            ThreadStandard::MetricFine => "metric_fine",
            ThreadStandard::Unc => "unc",
            ThreadStandard::Unf => "unf",
            ThreadStandard::Custom => "custom",
        }
    }
    pub fn from_keyword(s: &str) -> Option<ThreadStandard> {
        let s = s.to_ascii_lowercase().replace([' ', '-'], "_");
        match s.as_str() {
            "metric" | "metric_coarse" | "iso" | "m" => Some(ThreadStandard::MetricCoarse),
            "metric_fine" | "fine" | "mf" => Some(ThreadStandard::MetricFine),
            "unc" => Some(ThreadStandard::Unc),
            "unf" => Some(ThreadStandard::Unf),
            "custom" => Some(ThreadStandard::Custom),
            _ => None,
        }
    }
}

/// One standard size: designation, major diameter and pitch (mm).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThreadSize {
    pub name: String,
    pub major: f64,
    pub pitch: f64,
}

impl ThreadSize {
    /// Basic minor diameter of the internal thread (tap drill size):
    /// D1 = D − 1.0825 P (60° forms).
    pub fn minor_internal(&self) -> f64 {
        self.major - 1.082532 * self.pitch
    }
}

const COARSE: [(f64, f64); 29] = [
    (1.6, 0.35), (2.0, 0.4), (2.5, 0.45), (3.0, 0.5), (3.5, 0.6), (4.0, 0.7), (5.0, 0.8), (6.0, 1.0),
    (8.0, 1.25), (10.0, 1.5), (12.0, 1.75), (14.0, 2.0), (16.0, 2.0), (18.0, 2.5), (20.0, 2.5), (22.0, 2.5),
    (24.0, 3.0), (27.0, 3.0), (30.0, 3.5), (33.0, 3.5), (36.0, 4.0), (39.0, 4.0), (42.0, 4.5), (45.0, 4.5),
    (48.0, 5.0), (52.0, 5.0), (56.0, 5.5), (60.0, 5.5), (64.0, 6.0),
];

const FINE: [(f64, f64); 30] = [
    (1.6, 0.2), (2.0, 0.25), (2.5, 0.35), (3.0, 0.35), (3.5, 0.35), (4.0, 0.5), (5.0, 0.5), (6.0, 0.75),
    (8.0, 1.0), (10.0, 1.25), (10.0, 1.0), (12.0, 1.5), (12.0, 1.25), (14.0, 1.5), (16.0, 1.5), (18.0, 1.5),
    (20.0, 1.5), (22.0, 1.5), (24.0, 2.0), (27.0, 2.0), (30.0, 2.0), (33.0, 2.0), (36.0, 3.0), (39.0, 3.0),
    (42.0, 3.0), (45.0, 3.0), (48.0, 3.0), (52.0, 4.0), (56.0, 4.0), (64.0, 4.0),
];

/// (designation, major diameter in inches, threads per inch).
const UNC: [(&str, f64, f64); 16] = [
    ("#4-40", 0.112, 40.0), ("#5-40", 0.125, 40.0), ("#6-32", 0.138, 32.0), ("#8-32", 0.164, 32.0),
    ("#10-24", 0.190, 24.0), ("#12-24", 0.216, 24.0), ("1/4-20", 0.25, 20.0), ("5/16-18", 0.3125, 18.0),
    ("3/8-16", 0.375, 16.0), ("7/16-14", 0.4375, 14.0), ("1/2-13", 0.5, 13.0), ("9/16-12", 0.5625, 12.0),
    ("5/8-11", 0.625, 11.0), ("3/4-10", 0.75, 10.0), ("7/8-9", 0.875, 9.0), ("1-8", 1.0, 8.0),
];

const UNF: [(&str, f64, f64); 16] = [
    ("#4-48", 0.112, 48.0), ("#5-44", 0.125, 44.0), ("#6-40", 0.138, 40.0), ("#8-36", 0.164, 36.0),
    ("#10-32", 0.190, 32.0), ("#12-28", 0.216, 28.0), ("1/4-28", 0.25, 28.0), ("5/16-24", 0.3125, 24.0),
    ("3/8-24", 0.375, 24.0), ("7/16-20", 0.4375, 20.0), ("1/2-20", 0.5, 20.0), ("9/16-18", 0.5625, 18.0),
    ("5/8-18", 0.625, 18.0), ("3/4-16", 0.75, 16.0), ("7/8-14", 0.875, 14.0), ("1-12", 1.0, 12.0),
];

fn metric_name(d: f64, p: f64, fine: bool) -> String {
    let ds = if d.fract() == 0.0 { format!("{d:.0}") } else { format!("{d}") };
    if fine { format!("M{ds}x{p}") } else { format!("M{ds}") }
}

/// Every size of a standard (empty for Custom), ascending diameter.
pub fn sizes(std: ThreadStandard) -> Vec<ThreadSize> {
    match std {
        ThreadStandard::MetricCoarse => COARSE.iter().map(|&(d, p)| ThreadSize { name: metric_name(d, p, false), major: d, pitch: p }).collect(),
        ThreadStandard::MetricFine => FINE.iter().map(|&(d, p)| ThreadSize { name: metric_name(d, p, true), major: d, pitch: p }).collect(),
        ThreadStandard::Unc | ThreadStandard::Unf => {
            let t = if std == ThreadStandard::Unc { &UNC } else { &UNF };
            t.iter().map(|&(n, d, tpi)| ThreadSize { name: n.to_string(), major: d * 25.4, pitch: 25.4 / tpi }).collect()
        }
        ThreadStandard::Custom => Vec::new(),
    }
}

/// The size that best fits a cylindrical face of diameter `dia`: external
/// threads compare the major diameter, internal ones the tap-drill (minor)
/// diameter.
pub fn closest_size(std: ThreadStandard, dia: f64, internal: bool) -> Option<ThreadSize> {
    let key = |s: &ThreadSize| if internal { s.minor_internal() } else { s.major };
    sizes(std).into_iter().min_by(|a, b| (key(a) - dia).abs().total_cmp(&(key(b) - dia).abs()))
}

/// Find a size by designation (case-insensitive, "M8x1" or "m8 x 1").
pub fn find_size(std: ThreadStandard, name: &str) -> Option<ThreadSize> {
    let norm = |s: &str| s.to_lowercase().replace(' ', "").replace('×', "x");
    let want = norm(name);
    sizes(std).into_iter().find(|s| norm(&s.name) == want)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables() {
        assert_eq!(sizes(ThreadStandard::MetricCoarse).len(), 29);
        let m8 = closest_size(ThreadStandard::MetricCoarse, 7.9, false).unwrap();
        assert_eq!((m8.name.as_str(), m8.pitch), ("M8", 1.25));
        // A 6.8 mm tap-drill hole is an M8 internal thread.
        assert_eq!(closest_size(ThreadStandard::MetricCoarse, 6.8, true).unwrap().name, "M8");
        let q = closest_size(ThreadStandard::Unc, 6.35, false).unwrap();
        assert_eq!(q.name, "1/4-20");
        assert!((q.pitch - 1.27).abs() < 1e-12);
        assert_eq!(find_size(ThreadStandard::MetricFine, "m10 x 1").unwrap().pitch, 1.0);
        assert!(sizes(ThreadStandard::Unf).iter().all(|s| s.pitch < 0.65 * 25.4 / 12.0 + 1.0));
    }
}
