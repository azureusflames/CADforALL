//! Hardware (mm): hex standoffs, threaded rod, retaining rings, collars.
//!
//! Sources:
//! * Hex standoffs (brass PCB spacers): **vendor-typical** (Würth
//!   WA-SMSI / Keystone / Ettinger catalogues): M2 s 4, M2.5 s 5, M3 s 5.5,
//!   M4 s 7; male stud length 4 / 5 / 6 / 7. No standard.
//! * DIN 976-1 threaded rod (form A, full thread, ends chamfered): ISO
//!   coarse pitch; stock lengths up to 1000 mm, any length accepted.
//! * DIN 471:2011 external circlips and DIN 472:2011 internal circlips,
//!   normal type (fasten.it norm pages): s, d3 (free Ø), a (lug height),
//!   b (section width), d5 (hole Ø), groove Ø d2, groove width m, edge
//!   distance n. Section width modelled constant (the real ring tapers
//!   toward the lugs).
//! * DIN 6799:2011 retaining washers (E-clips) (fasten.it): groove Ø d,
//!   OD d2 max, s, mouth a, shaft range, groove width m, edge n. The three
//!   contact prongs are simplified to a C-ring with the mouth width a.
//! * DIN 705 form A set-screw collars (Ø d, OD, width b, set screw);
//!   matches RS PRO / Ruland one-piece metric collars.

/// Hex standoff (spacer).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StandoffRow {
    pub size: &'static str,
    pub d: f64,
    pub pitch: f64,
    /// Across flats.
    pub s: f64,
    /// Male stud length.
    pub stud: f64,
    pub l: (f64, f64),
}

const fn so(size: &'static str, d: f64, pitch: f64, s: f64, stud: f64, l: (f64, f64)) -> StandoffRow {
    StandoffRow { size, d, pitch, s, stud, l }
}

pub const STANDOFFS: [StandoffRow; 4] = [
    so("M2", 2.0, 0.4, 4.0, 4.0, (3.0, 20.0)),
    so("M2.5", 2.5, 0.45, 5.0, 5.0, (3.0, 25.0)),
    so("M3", 3.0, 0.5, 5.5, 6.0, (3.0, 40.0)),
    so("M4", 4.0, 0.7, 7.0, 7.0, (5.0, 40.0)),
];

/// Standoff body lengths (mm).
pub const STANDOFF_LENGTHS: [f64; 14] = [3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 15.0, 18.0, 20.0, 25.0, 30.0, 35.0, 40.0];

/// DIN 976 threaded rod: (size, d, pitch).
pub const DIN976: [(&str, f64, f64); 10] = [
    ("M3", 3.0, 0.5),
    ("M4", 4.0, 0.7),
    ("M5", 5.0, 0.8),
    ("M6", 6.0, 1.0),
    ("M8", 8.0, 1.25),
    ("M10", 10.0, 1.5),
    ("M12", 12.0, 1.75),
    ("M16", 16.0, 2.0),
    ("M20", 20.0, 2.5),
    ("M24", 24.0, 3.0),
];

/// Threaded rod lengths offered in the list (any length accepted).
pub const ROD_LENGTHS: [f64; 16] = [10.0, 16.0, 20.0, 25.0, 30.0, 40.0, 50.0, 60.0, 80.0, 100.0, 120.0, 150.0, 200.0, 300.0, 500.0, 1000.0];

/// Circlip (DIN 471 external / DIN 472 internal), keyed by shaft / bore Ø.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CirclipRow {
    pub size: &'static str,
    /// Shaft (471) or bore (472) Ø.
    pub d1: f64,
    /// Thickness.
    pub s: f64,
    /// Free inner (471) / outer (472) Ø.
    pub d3: f64,
    /// Lug height (radial).
    pub a: f64,
    /// Section width.
    pub b: f64,
    /// Hole Ø.
    pub d5: f64,
    /// Groove Ø.
    pub d2: f64,
    /// Groove width.
    pub m: f64,
    /// Min. distance groove → shaft end.
    pub n: f64,
}

#[allow(clippy::too_many_arguments)]
const fn cl(size: &'static str, d1: f64, s: f64, d3: f64, a: f64, b: f64, d5: f64, d2: f64, m: f64, n: f64) -> CirclipRow {
    CirclipRow { size, d1, s, d3, a, b, d5, d2, m, n }
}

pub const DIN471: [CirclipRow; 12] = [
    cl("3", 3.0, 0.4, 2.7, 1.9, 0.8, 1.0, 2.8, 0.5, 0.3),
    cl("4", 4.0, 0.4, 3.7, 2.2, 0.9, 1.0, 3.8, 0.5, 0.3),
    cl("5", 5.0, 0.6, 4.7, 2.5, 1.1, 1.0, 4.8, 0.7, 0.3),
    cl("6", 6.0, 0.7, 5.6, 2.7, 1.3, 1.2, 5.7, 0.8, 0.5),
    cl("8", 8.0, 0.8, 7.4, 3.2, 1.5, 1.2, 7.6, 0.9, 0.6),
    cl("10", 10.0, 1.0, 9.3, 3.3, 1.8, 1.5, 9.6, 1.1, 0.6),
    cl("12", 12.0, 1.0, 11.0, 3.3, 1.8, 1.7, 11.5, 1.1, 0.8),
    cl("15", 15.0, 1.0, 13.8, 3.6, 2.2, 1.7, 14.3, 1.1, 1.1),
    cl("17", 17.0, 1.0, 15.7, 3.8, 2.3, 1.7, 16.2, 1.1, 1.2),
    cl("20", 20.0, 1.2, 18.5, 4.0, 2.6, 2.0, 19.0, 1.3, 1.5),
    cl("25", 25.0, 1.2, 23.2, 4.4, 3.0, 2.0, 23.9, 1.3, 1.7),
    cl("30", 30.0, 1.5, 27.9, 5.0, 3.5, 2.0, 28.6, 1.6, 2.1),
];

pub const DIN472: [CirclipRow; 8] = [
    cl("8", 8.0, 0.8, 8.7, 2.4, 1.1, 1.0, 8.4, 0.9, 0.6),
    cl("10", 10.0, 1.0, 10.8, 3.2, 1.4, 1.2, 10.4, 1.1, 0.6),
    cl("12", 12.0, 1.0, 13.0, 3.4, 1.7, 1.5, 12.5, 1.1, 0.8),
    cl("15", 15.0, 1.0, 16.2, 3.7, 2.0, 1.7, 15.7, 1.1, 1.1),
    cl("17", 17.0, 1.0, 18.3, 3.9, 2.1, 1.7, 17.8, 1.1, 1.2),
    cl("20", 20.0, 1.0, 21.5, 4.2, 2.3, 2.0, 21.0, 1.1, 1.5),
    cl("25", 25.0, 1.2, 26.9, 4.5, 2.7, 2.0, 26.2, 1.3, 1.8),
    cl("30", 30.0, 1.2, 32.1, 4.8, 3.0, 2.0, 31.4, 1.3, 2.1),
];

/// DIN 6799 E-clip, keyed by groove Ø.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EClipRow {
    pub size: &'static str,
    /// Groove Ø.
    pub d: f64,
    /// Outer Ø.
    pub od: f64,
    pub s: f64,
    /// Mouth width.
    pub a: f64,
    /// Shaft Ø range.
    pub shaft: (f64, f64),
    /// Groove width.
    pub m: f64,
    pub n: f64,
}

#[allow(clippy::too_many_arguments)]
const fn ec(size: &'static str, d: f64, od: f64, s: f64, a: f64, shaft: (f64, f64), m: f64, n: f64) -> EClipRow {
    EClipRow { size, d, od, s, a, shaft, m, n }
}

pub const DIN6799: [EClipRow; 13] = [
    ec("1.5", 1.5, 4.25, 0.4, 1.28, (2.0, 2.5), 0.44, 0.8),
    ec("1.9", 1.9, 4.8, 0.5, 1.61, (2.5, 3.0), 0.54, 1.0),
    ec("2.3", 2.3, 6.3, 0.6, 1.94, (3.0, 4.0), 0.64, 1.0),
    ec("3.2", 3.2, 7.3, 0.6, 2.7, (4.0, 5.0), 0.64, 1.0),
    ec("4", 4.0, 9.3, 0.7, 3.34, (5.0, 7.0), 0.74, 1.2),
    ec("5", 5.0, 11.3, 0.7, 4.11, (6.0, 8.0), 0.74, 1.2),
    ec("6", 6.0, 12.3, 0.7, 5.26, (7.0, 9.0), 0.74, 1.2),
    ec("7", 7.0, 14.3, 0.9, 5.84, (8.0, 11.0), 0.94, 1.5),
    ec("8", 8.0, 16.3, 1.0, 6.52, (9.0, 12.0), 1.05, 1.8),
    ec("9", 9.0, 18.8, 1.1, 7.63, (10.0, 14.0), 1.15, 2.0),
    ec("10", 10.0, 20.4, 1.2, 8.32, (11.0, 15.0), 1.25, 2.0),
    ec("12", 12.0, 23.4, 1.3, 10.45, (13.0, 18.0), 1.35, 2.5),
    ec("15", 15.0, 29.4, 1.5, 12.61, (16.0, 24.0), 1.55, 3.0),
];

/// DIN 705 A set-screw shaft collar: bore, OD, width, set screw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CollarRow {
    pub size: &'static str,
    pub d: f64,
    pub od: f64,
    pub b: f64,
    /// Set screw thread Ø and pitch.
    pub screw: (f64, f64),
}

const fn co(size: &'static str, d: f64, od: f64, b: f64, screw: (f64, f64)) -> CollarRow {
    CollarRow { size, d, od, b, screw }
}

pub const DIN705: [CollarRow; 11] = [
    co("3", 3.0, 7.0, 5.0, (2.5, 0.45)),
    co("4", 4.0, 8.0, 5.0, (2.5, 0.45)),
    co("5", 5.0, 10.0, 6.0, (3.0, 0.5)),
    co("6", 6.0, 12.0, 8.0, (4.0, 0.7)),
    co("8", 8.0, 16.0, 8.0, (4.0, 0.7)),
    co("10", 10.0, 20.0, 10.0, (5.0, 0.8)),
    co("12", 12.0, 22.0, 12.0, (6.0, 1.0)),
    co("14", 14.0, 25.0, 12.0, (6.0, 1.0)),
    co("15", 15.0, 25.0, 12.0, (6.0, 1.0)),
    co("16", 16.0, 28.0, 12.0, (6.0, 1.0)),
    co("20", 20.0, 32.0, 14.0, (6.0, 1.0)),
];
