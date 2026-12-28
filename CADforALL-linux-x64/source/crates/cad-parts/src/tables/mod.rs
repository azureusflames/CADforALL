//! Dimension tables of every part kind and the size/length lookups.

pub mod extra_index;
pub mod hardware;
pub mod imperial;
pub mod misc;
pub mod nuts_extra;
pub mod nuts_washers;
pub mod screws;
pub mod screws_extra;

use crate::catalog::{LengthOption, PartKind};
use imperial::{IN, INCH_LENGTHS, SAE_WASHERS, UNC_NUTS, UNC_SHCS};
use misc::{BEARINGS, INSERTS, INSERT_LENGTHS, ISO8734};
use nuts_washers::{DIN127B, ISO4032, ISO7040, ISO7089};
use screws::{ScrewRow, ISO10642, ISO4014, ISO4017, ISO4026, ISO4762, ISO7380};

/// ISO R 497 / ISO 888 preferred screw lengths (mm).
pub const METRIC_LENGTHS: [f64; 39] = [
    2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 25.0, 28.0, 30.0, 35.0, 40.0, 45.0, 50.0, 55.0,
    60.0, 65.0, 70.0, 75.0, 80.0, 90.0, 100.0, 110.0, 120.0, 130.0, 140.0, 150.0, 160.0, 180.0, 200.0, 220.0, 240.0,
];

/// Metric screw table of a kind (None for non-screws).
pub fn screw_table(kind: PartKind) -> Option<&'static [ScrewRow]> {
    Some(match kind {
        PartKind::SocketHeadCapScrew => &ISO4762,
        PartKind::HexBolt => &ISO4014,
        PartKind::HexScrew => &ISO4017,
        PartKind::ButtonHeadScrew => &ISO7380,
        PartKind::CountersunkScrew => &ISO10642,
        PartKind::SetScrew => &ISO4026,
        _ => return None,
    })
}

pub fn sizes(kind: PartKind) -> Vec<&'static str> {
    if let Some(t) = screw_table(kind) {
        return t.iter().map(|r| r.size).collect();
    }
    match kind {
        PartKind::HexNut => ISO4032.iter().map(|r| r.size).collect(),
        PartKind::NylonLockNut => ISO7040.iter().map(|r| r.size).collect(),
        PartKind::FlatWasher => ISO7089.iter().map(|r| r.size).collect(),
        PartKind::SpringWasher => DIN127B.iter().map(|r| r.size).collect(),
        PartKind::HeatSetInsert => INSERTS.iter().map(|r| r.size).collect(),
        PartKind::BallBearing => BEARINGS.iter().map(|r| r.size).collect(),
        PartKind::DowelPin => ISO8734.iter().map(|r| r.size).collect(),
        PartKind::UncSocketHeadCapScrew => UNC_SHCS.iter().map(|r| r.size).collect(),
        PartKind::UncHexNut => UNC_NUTS.iter().map(|r| r.size).collect(),
        PartKind::SaeFlatWasher => SAE_WASHERS.iter().map(|r| r.size).collect(),
        _ => extra_index::sizes(kind),
    }
}

/// Case-insensitive size lookup across any static part row slice.
pub fn find_row<T: Copy>(table: &[T], size: &str, key: impl Fn(&T) -> &str) -> Option<T> {
    let s = size.trim();
    table.iter().copied().find(|r| key(r).eq_ignore_ascii_case(s))
}

/// Nominal (thread / pin / bore) diameter in mm.
pub fn nominal_diameter(kind: PartKind, size: &str) -> Option<f64> {
    if let Some(t) = screw_table(kind) {
        return screws::find(t, size).map(|r| r.d);
    }
    match kind {
        PartKind::HexNut => find_row(&ISO4032, size, |r| r.size).map(|r| r.d),
        PartKind::NylonLockNut => find_row(&ISO7040, size, |r| r.size).map(|r| r.d),
        PartKind::FlatWasher => find_row(&ISO7089, size, |r| r.size).map(|r| r.d1),
        PartKind::SpringWasher => find_row(&DIN127B, size, |r| r.size).map(|r| r.d1),
        PartKind::HeatSetInsert => find_row(&INSERTS, size, |r| r.size).map(|r| r.d),
        PartKind::BallBearing => find_row(&BEARINGS, size, |r| r.size).map(|r| r.d),
        PartKind::DowelPin => find_row(&ISO8734, size, |r| r.size).map(|r| r.d),
        PartKind::UncSocketHeadCapScrew => find_row(&UNC_SHCS, size, |r| r.size).map(|r| r.d * IN),
        PartKind::UncHexNut => find_row(&UNC_NUTS, size, |r| r.size).map(|r| r.d * IN),
        PartKind::SaeFlatWasher => find_row(&SAE_WASHERS, size, |r| r.size).map(|r| r.id * IN),
        _ => extra_index::nominal_diameter(kind, size),
    }
}

pub(crate) fn metric_options(range: (f64, f64), list: &[f64]) -> Vec<LengthOption> {
    list.iter()
        .copied()
        .filter(|l| *l >= range.0 - 1e-9 && *l <= range.1 + 1e-9)
        .map(|mm| LengthOption { mm, label: format!("{} mm", crate::catalog::round3(mm)) })
        .collect()
}

pub fn lengths(kind: PartKind, size: &str) -> Vec<LengthOption> {
    if !kind.has_length() {
        return Vec::new();
    }
    if let Some(t) = screw_table(kind) {
        return screws::find(t, size).map(|r| metric_options(r.l, &METRIC_LENGTHS)).unwrap_or_default();
    }
    match kind {
        PartKind::HeatSetInsert => find_row(&INSERTS, size, |r| r.size).map(|r| metric_options(r.l, &INSERT_LENGTHS)).unwrap_or_default(),
        PartKind::DowelPin => find_row(&ISO8734, size, |r| r.size).map(|r| metric_options(r.l, &METRIC_LENGTHS)).unwrap_or_default(),
        PartKind::UncSocketHeadCapScrew => find_row(&UNC_SHCS, size, |r| r.size).map(|r| inch_options(r.l)).unwrap_or_default(),
        _ => extra_index::lengths(kind, size),
    }
}

/// Standard inch lengths within `range` (inches).
pub(crate) fn inch_options(range: (f64, f64)) -> Vec<LengthOption> {
    INCH_LENGTHS
        .iter()
        .filter(|l| **l >= range.0 - 1e-9 && **l <= range.1 + 1e-9)
        .map(|l| LengthOption { mm: l * IN, label: format!("{} in", imperial::fraction(*l)) })
        .collect()
}

/// Inch fraction label of a length in mm ("3/4").
pub fn inch_label(mm: f64) -> String {
    imperial::fraction(mm / IN)
}
