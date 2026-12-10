//! Metric screw tables (all values in mm, nominal / maximum values of the
//! standards' dimension tables).
//!
//! Sources (dimension tables as reproduced by fastener suppliers, e.g.
//! fasten.it norm pages, Bossard/Würth/Böllhoff catalogues, Westfield
//! Fasteners data sheets):
//! * ISO 4762:2004 — d_k max (plain head), k max = d, s nominal, t min, b ref.
//! * ISO 4014:2011 / ISO 4017:2014 — s nominal, k nominal; b = 2d + 6
//!   (l ≤ 125), 2d + 12 (125 < l ≤ 200), 2d + 25 (l > 200).
//! * ISO 7380-1:2011 — d_k max, k max, s nominal, t min.
//! * ISO 10642:2004 — d_k theoretical max (90° head), k max = (d_k − d)/2,
//!   s nominal, t min.
//! * ISO 4026:2003 — d_p max (= DIN 913), s nominal, t min (long screws).

/// One size row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrewRow {
    pub size: &'static str,
    pub d: f64,
    pub pitch: f64,
    /// Head Ø (socket/button/countersunk) or across flats (hex heads) or
    /// point Ø (set screws).
    pub head: f64,
    /// Head height (k).
    pub k: f64,
    /// Hex key size s (socket) — unused for hex heads.
    pub key: f64,
    /// Socket depth t.
    pub t: f64,
    /// Thread length b for long screws (0 = fully threaded).
    pub b: f64,
    /// Standard length range.
    pub l: (f64, f64),
}

#[allow(clippy::too_many_arguments)]
const fn r(size: &'static str, d: f64, pitch: f64, head: f64, k: f64, key: f64, t: f64, b: f64, l: (f64, f64)) -> ScrewRow {
    ScrewRow { size, d, pitch, head, k, key, t, b, l }
}

/// ISO 4762 socket head cap screws.
pub const ISO4762: [ScrewRow; 12] = [
    r("M1.6", 1.6, 0.35, 3.0, 1.6, 1.5, 0.7, 15.0, (2.5, 16.0)),
    r("M2", 2.0, 0.4, 3.8, 2.0, 1.5, 1.0, 16.0, (3.0, 20.0)),
    r("M2.5", 2.5, 0.45, 4.5, 2.5, 2.0, 1.1, 17.0, (4.0, 25.0)),
    r("M3", 3.0, 0.5, 5.5, 3.0, 2.5, 1.3, 18.0, (5.0, 30.0)),
    r("M4", 4.0, 0.7, 7.0, 4.0, 3.0, 2.0, 20.0, (6.0, 40.0)),
    r("M5", 5.0, 0.8, 8.5, 5.0, 4.0, 2.5, 22.0, (8.0, 50.0)),
    r("M6", 6.0, 1.0, 10.0, 6.0, 5.0, 3.0, 24.0, (10.0, 60.0)),
    r("M8", 8.0, 1.25, 13.0, 8.0, 6.0, 4.0, 28.0, (12.0, 80.0)),
    r("M10", 10.0, 1.5, 16.0, 10.0, 8.0, 5.0, 32.0, (16.0, 100.0)),
    r("M12", 12.0, 1.75, 18.0, 12.0, 10.0, 6.0, 36.0, (20.0, 120.0)),
    r("M16", 16.0, 2.0, 24.0, 16.0, 14.0, 8.0, 44.0, (25.0, 160.0)),
    r("M20", 20.0, 2.5, 30.0, 20.0, 17.0, 10.0, 52.0, (30.0, 200.0)),
];

/// ISO 4014 hex bolts (head = s, k); `b` filled by [`hex_bolt_b`].
pub const ISO4014: [ScrewRow; 9] = [
    r("M4", 4.0, 0.7, 7.0, 2.8, 0.0, 0.0, 14.0, (25.0, 40.0)),
    r("M5", 5.0, 0.8, 8.0, 3.5, 0.0, 0.0, 16.0, (25.0, 50.0)),
    r("M6", 6.0, 1.0, 10.0, 4.0, 0.0, 0.0, 18.0, (30.0, 60.0)),
    r("M8", 8.0, 1.25, 13.0, 5.3, 0.0, 0.0, 22.0, (40.0, 80.0)),
    r("M10", 10.0, 1.5, 16.0, 6.4, 0.0, 0.0, 26.0, (45.0, 100.0)),
    r("M12", 12.0, 1.75, 18.0, 7.5, 0.0, 0.0, 30.0, (50.0, 120.0)),
    r("M16", 16.0, 2.0, 24.0, 10.0, 0.0, 0.0, 38.0, (65.0, 160.0)),
    r("M20", 20.0, 2.5, 30.0, 12.5, 0.0, 0.0, 46.0, (80.0, 200.0)),
    r("M24", 24.0, 3.0, 36.0, 15.0, 0.0, 0.0, 54.0, (90.0, 240.0)),
];

/// ISO 4017 hex screws (fully threaded).
pub const ISO4017: [ScrewRow; 10] = [
    r("M3", 3.0, 0.5, 5.5, 2.0, 0.0, 0.0, 0.0, (6.0, 30.0)),
    r("M4", 4.0, 0.7, 7.0, 2.8, 0.0, 0.0, 0.0, (8.0, 40.0)),
    r("M5", 5.0, 0.8, 8.0, 3.5, 0.0, 0.0, 0.0, (10.0, 50.0)),
    r("M6", 6.0, 1.0, 10.0, 4.0, 0.0, 0.0, 0.0, (12.0, 60.0)),
    r("M8", 8.0, 1.25, 13.0, 5.3, 0.0, 0.0, 0.0, (16.0, 80.0)),
    r("M10", 10.0, 1.5, 16.0, 6.4, 0.0, 0.0, 0.0, (20.0, 100.0)),
    r("M12", 12.0, 1.75, 18.0, 7.5, 0.0, 0.0, 0.0, (25.0, 120.0)),
    r("M16", 16.0, 2.0, 24.0, 10.0, 0.0, 0.0, 0.0, (30.0, 150.0)),
    r("M20", 20.0, 2.5, 30.0, 12.5, 0.0, 0.0, 0.0, (40.0, 150.0)),
    r("M24", 24.0, 3.0, 36.0, 15.0, 0.0, 0.0, 0.0, (50.0, 150.0)),
];

/// ISO 7380-1 button head screws (fully threaded in the listed range).
/// M2 / M2.5 are not in ISO 7380-1 (it starts at M3): manufacturer values
/// (Westfield Fasteners / Accu data sheets: M2 d_k 3.5, k 1.3, s 1.3;
/// M2.5 d_k 4.5, k 1.5, s 1.5).
pub const ISO7380: [ScrewRow; 9] = [
    r("M2", 2.0, 0.4, 3.5, 1.3, 1.3, 0.7, 0.0, (3.0, 12.0)),
    r("M2.5", 2.5, 0.45, 4.5, 1.5, 1.5, 0.85, 0.0, (4.0, 16.0)),
    r("M3", 3.0, 0.5, 5.7, 1.65, 2.0, 1.04, 0.0, (6.0, 16.0)),
    r("M4", 4.0, 0.7, 7.6, 2.2, 2.5, 1.3, 0.0, (6.0, 20.0)),
    r("M5", 5.0, 0.8, 9.5, 2.75, 3.0, 1.56, 0.0, (8.0, 30.0)),
    r("M6", 6.0, 1.0, 10.5, 3.3, 4.0, 2.08, 0.0, (10.0, 30.0)),
    r("M8", 8.0, 1.25, 14.0, 4.4, 5.0, 2.6, 0.0, (12.0, 40.0)),
    r("M10", 10.0, 1.5, 17.5, 5.5, 6.0, 3.12, 0.0, (16.0, 40.0)),
    r("M12", 12.0, 1.75, 21.0, 6.6, 8.0, 4.16, 0.0, (20.0, 50.0)),
];

/// ISO 10642 countersunk socket screws (length includes the head).
/// M2 / M2.5: manufacturer-typical heads (d_k ≈ 2.2 d, k = (d_k − d)/2,
/// s 1.3 / 1.5; suppliers list d_k 4.1–4.7 / 5.5–5.9), kept below the
/// ISO 15065 countersink Ø 4.6 / 5.7 of the Hole feature.
pub const ISO10642: [ScrewRow; 11] = [
    r("M2", 2.0, 0.4, 4.4, 1.2, 1.3, 0.7, 16.0, (4.0, 20.0)),
    r("M2.5", 2.5, 0.45, 5.5, 1.5, 1.5, 0.85, 17.0, (5.0, 25.0)),
    r("M3", 3.0, 0.5, 6.72, 1.86, 2.0, 1.1, 18.0, (8.0, 30.0)),
    r("M4", 4.0, 0.7, 8.96, 2.48, 2.5, 1.5, 20.0, (8.0, 40.0)),
    r("M5", 5.0, 0.8, 11.2, 3.1, 3.0, 1.9, 22.0, (8.0, 50.0)),
    r("M6", 6.0, 1.0, 13.44, 3.72, 4.0, 2.2, 24.0, (8.0, 60.0)),
    r("M8", 8.0, 1.25, 17.92, 4.96, 5.0, 3.0, 28.0, (10.0, 80.0)),
    r("M10", 10.0, 1.5, 22.4, 6.2, 6.0, 3.6, 32.0, (12.0, 100.0)),
    r("M12", 12.0, 1.75, 26.88, 7.44, 8.0, 4.3, 36.0, (20.0, 100.0)),
    r("M16", 16.0, 2.0, 33.6, 8.8, 10.0, 4.5, 44.0, (30.0, 100.0)),
    r("M20", 20.0, 2.5, 40.32, 10.16, 12.0, 4.8, 52.0, (35.0, 100.0)),
];

/// ISO 4026 set screws, flat point (`head` = point Ø d_p).
/// M1.6–M2.5 rows: DIN 913 / ISO 4026 d_p max, s, t min.
pub const ISO4026: [ScrewRow; 10] = [
    r("M1.6", 1.6, 0.35, 0.8, 0.0, 0.7, 0.7, 0.0, (2.0, 8.0)),
    r("M2", 2.0, 0.4, 1.0, 0.0, 0.9, 0.8, 0.0, (2.0, 10.0)),
    r("M2.5", 2.5, 0.45, 1.5, 0.0, 1.3, 1.2, 0.0, (2.5, 12.0)),
    r("M3", 3.0, 0.5, 2.0, 0.0, 1.5, 1.5, 0.0, (3.0, 16.0)),
    r("M4", 4.0, 0.7, 2.5, 0.0, 2.0, 2.0, 0.0, (4.0, 20.0)),
    r("M5", 5.0, 0.8, 3.5, 0.0, 2.5, 2.0, 0.0, (5.0, 25.0)),
    r("M6", 6.0, 1.0, 4.0, 0.0, 3.0, 3.0, 0.0, (6.0, 30.0)),
    r("M8", 8.0, 1.25, 5.5, 0.0, 4.0, 4.0, 0.0, (8.0, 40.0)),
    r("M10", 10.0, 1.5, 7.0, 0.0, 5.0, 4.8, 0.0, (10.0, 50.0)),
    r("M12", 12.0, 1.75, 8.5, 0.0, 6.0, 6.4, 0.0, (12.0, 60.0)),
];

/// ISO 4014 thread length b for a bolt of length `l`.
pub fn hex_bolt_b(d: f64, l: f64) -> f64 {
    if l <= 125.0 {
        2.0 * d + 6.0
    } else if l <= 200.0 {
        2.0 * d + 12.0
    } else {
        2.0 * d + 25.0
    }
}

/// Threaded length of a screw with thread length `b` (0 = full) and
/// length `l`: screws too short for the plain shank of the standard are
/// fully threaded (approximation of the standards' "threaded to the head"
/// line: l ≤ b + d).
pub fn threaded_length(b: f64, d: f64, l: f64) -> f64 {
    if b <= 0.0 || l <= b + d { l } else { b }
}

pub fn find(table: &[ScrewRow], size: &str) -> Option<ScrewRow> {
    table.iter().copied().find(|r| r.size.eq_ignore_ascii_case(size.trim()))
}
