//! Further nuts (mm): square, flange, T-slot, wing and cap nuts.
//!
//! Sources:
//! * DIN 557:1994 square nuts and DIN 562:1990 thin square nuts — s, m
//!   (supplier tables, e.g. fasten.it / Bossard).
//! * ISO 4161:1999 hexagon nuts with flange (≈ DIN 6923; M10 key 15 per
//!   ISO, DIN 6923 used 15 too) — s, d_c max, m max (incl. flange), c min.
//! * DIN 315:1998 wing nuts, rounded wings (fasten.it norm page, max
//!   values): hub Ø D1, wing span e, height h, wing thickness g, hub
//!   height m. Wings modelled as flat plates with a chamfered outline.
//! * DIN 1587:2014 hexagon domed cap nuts, high type (fasten.it): s, d_k
//!   max, h nom, m max (hex height), t min (thread depth).
//! * T-slot nuts for 20/30/40 aluminium extrusions: **vendor-typical**
//!   dimensions (Misumi HFS / Item / generic 2020 / 3030 / 4040 slot-6 and
//!   slot-8 nuts; no standard). 2020: slot 6 (neck 5.8 × 1.5, body 10 ×
//!   2.8, length 10); 3030: slot 8 (7.8 × 2.0, 15 × 3.8, 15); 4040: slot 8
//!   (7.8 × 2.3, 16 × 4.5, 16). Check the extrusion vendor's slot drawing.

/// Square nut (DIN 557 / 562): across flats s, height m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SquareRow {
    pub size: &'static str,
    pub d: f64,
    pub pitch: f64,
    pub s: f64,
    pub m: f64,
}

const fn sq(size: &'static str, d: f64, pitch: f64, s: f64, m: f64) -> SquareRow {
    SquareRow { size, d, pitch, s, m }
}

pub const DIN557: [SquareRow; 6] = [
    sq("M5", 5.0, 0.8, 8.0, 4.0),
    sq("M6", 6.0, 1.0, 10.0, 5.0),
    sq("M8", 8.0, 1.25, 13.0, 6.5),
    sq("M10", 10.0, 1.5, 17.0, 8.0),
    sq("M12", 12.0, 1.75, 19.0, 10.0),
    sq("M16", 16.0, 2.0, 24.0, 13.0),
];

pub const DIN562: [SquareRow; 8] = [
    sq("M2", 2.0, 0.4, 4.0, 1.2),
    sq("M2.5", 2.5, 0.45, 5.0, 1.6),
    sq("M3", 3.0, 0.5, 5.5, 1.8),
    sq("M4", 4.0, 0.7, 7.0, 2.2),
    sq("M5", 5.0, 0.8, 8.0, 2.7),
    sq("M6", 6.0, 1.0, 10.0, 3.2),
    sq("M8", 8.0, 1.25, 13.0, 4.0),
    sq("M10", 10.0, 1.5, 17.0, 5.0),
];

/// ISO 4161 flange nut: s, flange Ø dc, total height m, rim thickness c.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlangeNutRow {
    pub size: &'static str,
    pub d: f64,
    pub pitch: f64,
    pub s: f64,
    pub dc: f64,
    pub m: f64,
    pub c: f64,
}

const fn fl(size: &'static str, d: f64, pitch: f64, s: f64, dc: f64, m: f64, c: f64) -> FlangeNutRow {
    FlangeNutRow { size, d, pitch, s, dc, m, c }
}

pub const ISO4161: [FlangeNutRow; 6] = [
    fl("M5", 5.0, 0.8, 8.0, 11.8, 5.0, 1.0),
    fl("M6", 6.0, 1.0, 10.0, 14.2, 6.0, 1.1),
    fl("M8", 8.0, 1.25, 13.0, 17.9, 8.0, 1.2),
    fl("M10", 10.0, 1.5, 15.0, 21.8, 10.0, 1.5),
    fl("M12", 12.0, 1.75, 18.0, 26.0, 12.0, 1.8),
    fl("M16", 16.0, 2.0, 24.0, 34.5, 16.0, 2.4),
];

/// DIN 315 wing nut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WingRow {
    pub size: &'static str,
    pub d: f64,
    pub pitch: f64,
    /// Hub Ø at the bearing face.
    pub d1: f64,
    /// Wing span.
    pub e: f64,
    /// Total height.
    pub h: f64,
    /// Wing thickness.
    pub g: f64,
    /// Hub height.
    pub m: f64,
}

#[allow(clippy::too_many_arguments)]
const fn wg(size: &'static str, d: f64, pitch: f64, d1: f64, e: f64, h: f64, g: f64, m: f64) -> WingRow {
    WingRow { size, d, pitch, d1, e, h, g, m }
}

pub const DIN315: [WingRow; 7] = [
    wg("M4", 4.0, 0.7, 8.0, 20.0, 10.5, 1.9, 4.6),
    wg("M5", 5.0, 0.8, 11.0, 26.0, 13.0, 2.3, 6.5),
    wg("M6", 6.0, 1.0, 13.0, 33.0, 17.0, 2.3, 8.0),
    wg("M8", 8.0, 1.25, 16.0, 39.0, 20.0, 2.8, 10.0),
    wg("M10", 10.0, 1.5, 20.0, 51.0, 25.0, 4.4, 12.0),
    wg("M12", 12.0, 1.75, 23.0, 65.0, 35.5, 4.9, 14.0),
    wg("M16", 16.0, 2.0, 29.0, 73.0, 37.5, 6.4, 17.0),
];

/// DIN 1587 domed cap nut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapRow {
    pub size: &'static str,
    pub d: f64,
    pub pitch: f64,
    pub s: f64,
    /// Dome Ø.
    pub dk: f64,
    /// Total height.
    pub h: f64,
    /// Hexagon height.
    pub m: f64,
    /// Thread depth (min).
    pub t: f64,
}

#[allow(clippy::too_many_arguments)]
const fn cp(size: &'static str, d: f64, pitch: f64, s: f64, dk: f64, h: f64, m: f64, t: f64) -> CapRow {
    CapRow { size, d, pitch, s, dk, h, m, t }
}

pub const DIN1587: [CapRow; 8] = [
    cp("M4", 4.0, 0.7, 7.0, 6.5, 8.0, 4.1, 5.26),
    cp("M5", 5.0, 0.8, 8.0, 7.5, 10.0, 5.4, 7.21),
    cp("M6", 6.0, 1.0, 10.0, 9.5, 12.0, 6.0, 7.71),
    cp("M8", 8.0, 1.25, 13.0, 12.5, 15.0, 8.5, 10.7),
    cp("M10", 10.0, 1.5, 16.0, 15.0, 18.0, 10.0, 12.7),
    cp("M12", 12.0, 1.75, 18.0, 17.0, 22.0, 11.7, 15.7),
    cp("M16", 16.0, 2.0, 24.0, 23.0, 28.0, 16.0, 20.6),
    cp("M20", 20.0, 2.5, 30.0, 28.0, 34.0, 19.7, 25.6),
];

/// T-slot nut for aluminium extrusion (vendor-typical, see module docs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TNutRow {
    /// "2020 M5": profile series + thread.
    pub size: &'static str,
    pub d: f64,
    pub pitch: f64,
    /// Slot opening of the profile.
    pub slot: f64,
    pub neck_w: f64,
    pub neck_h: f64,
    pub body_w: f64,
    pub body_h: f64,
    /// Length along the slot.
    pub len: f64,
}

#[allow(clippy::too_many_arguments)]
const fn tn(size: &'static str, d: f64, pitch: f64, slot: f64, neck_w: f64, neck_h: f64, body_w: f64, body_h: f64, len: f64) -> TNutRow {
    TNutRow { size, d, pitch, slot, neck_w, neck_h, body_w, body_h, len }
}

pub const TNUTS: [TNutRow; 9] = [
    tn("2020 M3", 3.0, 0.5, 6.2, 5.8, 1.5, 10.0, 2.8, 10.0),
    tn("2020 M4", 4.0, 0.7, 6.2, 5.8, 1.5, 10.0, 2.8, 10.0),
    tn("2020 M5", 5.0, 0.8, 6.2, 5.8, 1.5, 10.0, 2.8, 10.0),
    tn("3030 M4", 4.0, 0.7, 8.2, 7.8, 2.0, 15.0, 3.8, 15.0),
    tn("3030 M5", 5.0, 0.8, 8.2, 7.8, 2.0, 15.0, 3.8, 15.0),
    tn("3030 M6", 6.0, 1.0, 8.2, 7.8, 2.0, 15.0, 3.8, 15.0),
    tn("4040 M4", 4.0, 0.7, 8.2, 7.8, 2.3, 16.0, 4.5, 16.0),
    tn("4040 M5", 5.0, 0.8, 8.2, 7.8, 2.3, 16.0, 4.5, 16.0),
    tn("4040 M6", 6.0, 1.0, 8.2, 7.8, 2.3, 16.0, 4.5, 16.0),
];
