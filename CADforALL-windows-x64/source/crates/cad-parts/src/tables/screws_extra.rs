//! Further screws: hex flange bolts, knurled thumb screws, self-tapping
//! screws for plastics (mm).
//!
//! Sources:
//! * ISO 4162:2012 hexagon flange bolts, small series (= DIN EN 1665 /
//!   DIN 6921 family): s max, d_c max, k max (head incl. flange), c min
//!   (flange thickness at the rim), as listed by AFT Fasteners' ISO 4162
//!   data page and globalfastener.com; b = 2d + 6 (l ≤ 125) as ISO 4014.
//!   Note ISO 4162 uses the reduced across-flats (M10: 13, M12: 15).
//! * DIN 464:2007 knurled thumb screws, high type (fasten.it norm page):
//!   d_k, collar Ø d_s, total head height h, collar height k, thread
//!   length b. Knurl not modelled (plain cylinder).
//! * Self-tapping screws for plastics ("PT" / Plastite style, 30° flank):
//!   **approximation** — no single standard fixes the dimensions. Pitch
//!   ≈ 0.45 d (EJOT PT / WN 1411 tables are close to this), pan head
//!   d_k ≈ 2 d, k ≈ 0.75 d (WN 1411-like), 90° countersunk head d_k ≈ 2 d;
//!   pilot hole ≈ 0.8 d (typical for ABS/PC; EJOT recommends 0.7–0.9 d
//!   depending on the plastic). Check the supplier sheet.

/// ISO 4162 hexagon flange bolt row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlangeBoltRow {
    pub size: &'static str,
    pub d: f64,
    pub pitch: f64,
    /// Across flats.
    pub s: f64,
    /// Flange Ø.
    pub dc: f64,
    /// Head height including the flange.
    pub k: f64,
    /// Flange rim thickness.
    pub c: f64,
    pub l: (f64, f64),
}

#[allow(clippy::too_many_arguments)]
const fn fb(size: &'static str, d: f64, pitch: f64, s: f64, dc: f64, k: f64, c: f64, l: (f64, f64)) -> FlangeBoltRow {
    FlangeBoltRow { size, d, pitch, s, dc, k, c, l }
}

pub const ISO4162: [FlangeBoltRow; 6] = [
    fb("M5", 5.0, 0.8, 7.0, 11.4, 5.6, 1.0, (10.0, 50.0)),
    fb("M6", 6.0, 1.0, 8.0, 13.6, 6.8, 1.1, (12.0, 60.0)),
    fb("M8", 8.0, 1.25, 10.0, 17.0, 8.5, 1.2, (16.0, 80.0)),
    fb("M10", 10.0, 1.5, 13.0, 20.8, 9.7, 1.5, (20.0, 100.0)),
    fb("M12", 12.0, 1.75, 15.0, 24.7, 11.9, 1.8, (25.0, 120.0)),
    fb("M16", 16.0, 2.0, 21.0, 32.8, 15.1, 2.4, (30.0, 160.0)),
];

/// DIN 464 knurled thumb screw row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThumbRow {
    pub size: &'static str,
    pub d: f64,
    pub pitch: f64,
    /// Knurled head Ø.
    pub dk: f64,
    /// Collar Ø.
    pub ds: f64,
    /// Total head height (collar + knurl).
    pub h: f64,
    /// Collar height.
    pub k: f64,
    /// Thread length.
    pub b: f64,
    pub l: (f64, f64),
}

#[allow(clippy::too_many_arguments)]
const fn th(size: &'static str, d: f64, pitch: f64, dk: f64, ds: f64, h: f64, k: f64, b: f64, l: (f64, f64)) -> ThumbRow {
    ThumbRow { size, d, pitch, dk, ds, h, k, b, l }
}

pub const DIN464: [ThumbRow; 8] = [
    th("M2", 2.0, 0.4, 9.0, 4.5, 5.3, 2.0, 6.0, (4.0, 12.0)),
    th("M2.5", 2.5, 0.45, 11.0, 5.0, 6.5, 2.5, 8.0, (5.0, 16.0)),
    th("M3", 3.0, 0.5, 12.0, 6.0, 7.5, 2.5, 9.0, (5.0, 20.0)),
    th("M4", 4.0, 0.7, 16.0, 8.0, 9.5, 3.5, 12.0, (6.0, 25.0)),
    th("M5", 5.0, 0.8, 20.0, 10.0, 11.5, 4.0, 15.0, (8.0, 30.0)),
    th("M6", 6.0, 1.0, 24.0, 12.0, 15.0, 5.0, 18.0, (10.0, 30.0)),
    th("M8", 8.0, 1.25, 30.0, 16.0, 18.0, 6.0, 24.0, (12.0, 40.0)),
    th("M10", 10.0, 1.5, 36.0, 20.0, 23.0, 8.0, 30.0, (16.0, 40.0)),
];

/// Self-tapping screw for plastics (approximate, see module docs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlasticRow {
    pub size: &'static str,
    pub d: f64,
    pub pitch: f64,
    /// Pan head Ø / height.
    pub pan_dk: f64,
    pub pan_k: f64,
    /// 90° countersunk head Ø.
    pub csk_dk: f64,
    /// Torx size (recess modelled as a hex socket of this key width).
    pub recess: f64,
    pub l: (f64, f64),
}

#[allow(clippy::too_many_arguments)]
const fn pt(size: &'static str, d: f64, pitch: f64, pan_dk: f64, pan_k: f64, csk_dk: f64, recess: f64, l: (f64, f64)) -> PlasticRow {
    PlasticRow { size, d, pitch, pan_dk, pan_k, csk_dk, recess, l }
}

pub const PLASTIC: [PlasticRow; 6] = [
    pt("2.2", 2.2, 1.0, 4.4, 1.6, 4.4, 1.0, (4.0, 12.0)),
    pt("2.5", 2.5, 1.1, 5.0, 1.9, 5.0, 1.2, (5.0, 16.0)),
    pt("3.0", 3.0, 1.35, 6.0, 2.2, 6.0, 1.5, (6.0, 20.0)),
    pt("3.5", 3.5, 1.6, 7.0, 2.6, 7.0, 1.8, (6.0, 25.0)),
    pt("4.0", 4.0, 1.8, 8.0, 3.0, 8.0, 2.0, (8.0, 30.0)),
    pt("5.0", 5.0, 2.2, 10.0, 3.7, 10.0, 2.5, (10.0, 40.0)),
];

/// Pilot hole Ø in plastic (≈ 0.8 d, see module docs).
pub fn plastic_pilot_hole(d: f64) -> f64 {
    (0.8 * d * 10.0).round() / 10.0
}
