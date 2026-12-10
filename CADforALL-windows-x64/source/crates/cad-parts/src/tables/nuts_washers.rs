//! Metric nuts and washers (mm).
//!
//! Sources (standard dimension tables as published in supplier catalogues /
//! fasten.it norm pages):
//! * ISO 4032:2012 hex nuts — s nominal, m max.
//! * ISO 7040:2012 nylon insert lock nuts — s, h max (total height); the
//!   hexagon is modelled with the ISO 4032 height m, the rest is the collar.
//! * ISO 7089:2000 plain washers normal series — d1 min, d2 max, h nominal.
//! * DIN 127:1987 form B spring washers — d1 min, d2 max, s (section
//!   thickness), h ≈ 2 s free height (modelled flat, height s).

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NutRow {
    pub size: &'static str,
    pub d: f64,
    pub pitch: f64,
    /// Across flats.
    pub s: f64,
    /// Hex height m (ISO 4032).
    pub m: f64,
    /// Total height (lock nuts; = m for plain nuts).
    pub h: f64,
}

const fn n(size: &'static str, d: f64, pitch: f64, s: f64, m: f64, h: f64) -> NutRow {
    NutRow { size, d, pitch, s, m, h }
}

pub const ISO4032: [NutRow; 13] = [
    n("M1.6", 1.6, 0.35, 3.2, 1.3, 1.3),
    n("M2", 2.0, 0.4, 4.0, 1.6, 1.6),
    n("M2.5", 2.5, 0.45, 5.0, 2.0, 2.0),
    n("M3", 3.0, 0.5, 5.5, 2.4, 2.4),
    n("M4", 4.0, 0.7, 7.0, 3.2, 3.2),
    n("M5", 5.0, 0.8, 8.0, 4.7, 4.7),
    n("M6", 6.0, 1.0, 10.0, 5.2, 5.2),
    n("M8", 8.0, 1.25, 13.0, 6.8, 6.8),
    n("M10", 10.0, 1.5, 16.0, 8.4, 8.4),
    n("M12", 12.0, 1.75, 18.0, 10.8, 10.8),
    n("M16", 16.0, 2.0, 24.0, 14.8, 14.8),
    n("M20", 20.0, 2.5, 30.0, 18.0, 18.0),
    n("M24", 24.0, 3.0, 36.0, 21.5, 21.5),
];

/// M2 / M2.5 are below ISO 7040's range: DIN 985-style manufacturer values
/// (McMaster / Aspen / Accu: s 4 / 5, total height 2.8 / 3.8).
pub const ISO7040: [NutRow; 12] = [
    n("M2", 2.0, 0.4, 4.0, 1.6, 2.8),
    n("M2.5", 2.5, 0.45, 5.0, 2.0, 3.8),
    n("M3", 3.0, 0.5, 5.5, 2.4, 4.5),
    n("M4", 4.0, 0.7, 7.0, 3.2, 6.0),
    n("M5", 5.0, 0.8, 8.0, 4.7, 6.8),
    n("M6", 6.0, 1.0, 10.0, 5.2, 8.0),
    n("M8", 8.0, 1.25, 13.0, 6.8, 9.5),
    n("M10", 10.0, 1.5, 16.0, 8.4, 11.9),
    n("M12", 12.0, 1.75, 18.0, 10.8, 14.9),
    n("M16", 16.0, 2.0, 24.0, 14.8, 19.1),
    n("M20", 20.0, 2.5, 30.0, 18.0, 22.8),
    n("M24", 24.0, 3.0, 36.0, 21.5, 27.1),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WasherRow {
    pub size: &'static str,
    /// Inner Ø.
    pub d1: f64,
    /// Outer Ø.
    pub d2: f64,
    /// Thickness.
    pub h: f64,
}

const fn w(size: &'static str, d1: f64, d2: f64, h: f64) -> WasherRow {
    WasherRow { size, d1, d2, h }
}

pub const ISO7089: [WasherRow; 13] = [
    w("M1.6", 1.7, 4.0, 0.3),
    w("M2", 2.2, 5.0, 0.3),
    w("M2.5", 2.7, 6.0, 0.5),
    w("M3", 3.2, 7.0, 0.5),
    w("M4", 4.3, 9.0, 0.8),
    w("M5", 5.3, 10.0, 1.0),
    w("M6", 6.4, 12.0, 1.6),
    w("M8", 8.4, 16.0, 1.6),
    w("M10", 10.5, 20.0, 2.0),
    w("M12", 13.0, 24.0, 2.5),
    w("M16", 17.0, 30.0, 3.0),
    w("M20", 21.0, 37.0, 3.0),
    w("M24", 25.0, 44.0, 4.0),
];

/// DIN 127 B (`h` = section thickness s).
pub const DIN127B: [WasherRow; 10] = [
    w("M3", 3.1, 6.2, 0.8),
    w("M4", 4.1, 7.6, 0.9),
    w("M5", 5.1, 9.2, 1.2),
    w("M6", 6.1, 11.8, 1.6),
    w("M8", 8.1, 14.8, 2.0),
    w("M10", 10.2, 18.1, 2.2),
    w("M12", 12.2, 21.1, 2.5),
    w("M16", 16.2, 27.4, 3.5),
    w("M20", 20.2, 33.6, 4.0),
    w("M24", 24.5, 40.0, 5.0),
];

pub fn find_nut(table: &[NutRow], size: &str) -> Option<NutRow> {
    table.iter().copied().find(|r| r.size.eq_ignore_ascii_case(size.trim()))
}

pub fn find_washer(table: &[WasherRow], size: &str) -> Option<WasherRow> {
    table.iter().copied().find(|r| r.size.eq_ignore_ascii_case(size.trim()))
}
