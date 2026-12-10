//! Heat-set inserts, ball bearings, dowel pins, clearance holes (mm).

/// Heat-set insert: thread, outer Ø, recommended hole Ø, length range.
///
/// Source: generic metric heat-set insert data (e.g. Albany County
/// Fasteners "Metric heat-set insert specifications"; similar to Ruthex /
/// CNC Kitchen sizes): hole Ø, insert OD, length range, minimum boss OD.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InsertRow {
    pub size: &'static str,
    pub d: f64,
    pub pitch: f64,
    pub od: f64,
    /// Recommended hole Ø in the printed part.
    pub hole: f64,
    pub l: (f64, f64),
    /// Minimum boss (wall) Ø around the insert.
    pub boss: f64,
}

const fn ins(size: &'static str, d: f64, pitch: f64, od: f64, hole: f64, l: (f64, f64), boss: f64) -> InsertRow {
    InsertRow { size, d, pitch, od, hole, l, boss }
}

/// M10: vendor-typical large insert (e.g. Kerb Konus / Tappex style):
/// OD 13.5, hole 12.7 — check the supplier sheet.
pub const INSERTS: [InsertRow; 8] = [
    ins("M2", 2.0, 0.4, 3.5, 3.2, (3.0, 5.0), 5.0),
    ins("M2.5", 2.5, 0.45, 4.0, 3.7, (3.5, 6.0), 5.5),
    ins("M3", 3.0, 0.5, 4.6, 4.0, (4.0, 6.0), 6.5),
    ins("M4", 4.0, 0.7, 6.0, 5.3, (5.0, 8.0), 8.5),
    ins("M5", 5.0, 0.8, 7.1, 6.4, (6.0, 10.0), 10.0),
    ins("M6", 6.0, 1.0, 8.4, 7.6, (8.0, 12.0), 11.5),
    ins("M8", 8.0, 1.25, 11.1, 10.2, (10.0, 16.0), 15.0),
    ins("M10", 10.0, 1.5, 13.5, 12.7, (12.0, 20.0), 19.0),
];

/// Insert lengths (mm) offered in the length list.
pub const INSERT_LENGTHS: [f64; 11] = [3.0, 3.5, 4.0, 5.0, 5.7, 6.0, 8.0, 10.0, 12.0, 16.0, 20.0];

/// Deep groove ball bearing: designation, bore d, outer Ø D, width B.
///
/// Source: ISO 15 boundary dimensions (dimension series 10/02 and the
/// miniature 6xx/68x/MR series) as listed by SKF / NSK / NMB catalogues.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BearingRow {
    pub size: &'static str,
    pub d: f64,
    pub od: f64,
    pub b: f64,
}

const fn br(size: &'static str, d: f64, od: f64, b: f64) -> BearingRow {
    BearingRow { size, d, od, b }
}

pub const BEARINGS: [BearingRow; 30] = [
    br("MR63", 3.0, 6.0, 2.5),
    br("MR74", 4.0, 7.0, 2.5),
    br("MR85", 5.0, 8.0, 2.5),
    br("MR105", 5.0, 10.0, 4.0),
    br("MR115", 5.0, 11.0, 4.0),
    br("MR117", 7.0, 11.0, 3.0),
    br("MR128", 8.0, 12.0, 3.5),
    br("MR148", 8.0, 14.0, 4.0),
    br("623", 3.0, 10.0, 4.0),
    br("624", 4.0, 13.0, 5.0),
    br("625", 5.0, 16.0, 5.0),
    br("626", 6.0, 19.0, 6.0),
    br("627", 7.0, 22.0, 7.0),
    br("608", 8.0, 22.0, 7.0),
    br("609", 9.0, 24.0, 7.0),
    br("688", 8.0, 16.0, 5.0),
    br("689", 9.0, 17.0, 5.0),
    br("6800", 10.0, 19.0, 5.0),
    br("6000", 10.0, 26.0, 8.0),
    br("6001", 12.0, 28.0, 8.0),
    br("6002", 15.0, 32.0, 9.0),
    br("6003", 17.0, 35.0, 10.0),
    br("6004", 20.0, 42.0, 12.0),
    br("6005", 25.0, 47.0, 12.0),
    br("6200", 10.0, 30.0, 9.0),
    br("6201", 12.0, 32.0, 10.0),
    br("6202", 15.0, 35.0, 11.0),
    br("6203", 17.0, 40.0, 12.0),
    br("6204", 20.0, 47.0, 14.0),
    br("6205", 25.0, 52.0, 15.0),
];

/// ISO 8734 dowel pin: d (m6 nominal), end chamfer c, length range.
///
/// Source: ISO 8734:1997 table (c ≈ 0.12–0.15 d) as listed by fastener
/// suppliers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinRow {
    pub size: &'static str,
    pub d: f64,
    pub c: f64,
    pub l: (f64, f64),
}

const fn pin(size: &'static str, d: f64, c: f64, l: (f64, f64)) -> PinRow {
    PinRow { size, d, c, l }
}

pub const ISO8734: [PinRow; 12] = [
    pin("1.5", 1.5, 0.3, (4.0, 16.0)),
    pin("2", 2.0, 0.35, (5.0, 20.0)),
    pin("2.5", 2.5, 0.4, (6.0, 24.0)),
    pin("3", 3.0, 0.45, (8.0, 30.0)),
    pin("4", 4.0, 0.6, (10.0, 40.0)),
    pin("5", 5.0, 0.75, (12.0, 50.0)),
    pin("6", 6.0, 0.9, (14.0, 60.0)),
    pin("8", 8.0, 1.2, (18.0, 80.0)),
    pin("10", 10.0, 1.5, (22.0, 100.0)),
    pin("12", 12.0, 1.8, (26.0, 100.0)),
    pin("16", 16.0, 2.5, (40.0, 100.0)),
    pin("20", 20.0, 3.0, (50.0, 100.0)),
];

/// ISO 273 clearance hole, medium series, for a metric thread of Ø `d`.
pub fn clearance_hole(d: f64) -> Option<f64> {
    const T: [(f64, f64); 13] = [
        (1.6, 1.8), (2.0, 2.4), (2.5, 2.9), (3.0, 3.4), (4.0, 4.5), (5.0, 5.5), (6.0, 6.6), (8.0, 9.0), (10.0, 11.0),
        (12.0, 13.5), (16.0, 17.5), (20.0, 22.0), (24.0, 26.0),
    ];
    T.iter().find(|(x, _)| (x - d).abs() < 1e-9).map(|t| t.1)
}
