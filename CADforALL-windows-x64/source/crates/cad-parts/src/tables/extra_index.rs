//! Size / diameter / length lookups of the part kinds added in the
//! hardware expansion (ADR-035), kept apart from `tables/mod.rs`.

use super::hardware::{DIN471, DIN472, DIN6799, DIN705, DIN976, ROD_LENGTHS, STANDOFFS, STANDOFF_LENGTHS};
use super::imperial::{IN, UNC_BUTTON, UNC_FLAT, UNC_LOCKNUTS};
use super::nuts_extra::{DIN1587, DIN315, DIN557, DIN562, ISO4161, TNUTS};
use super::screws_extra::{DIN464, ISO4162, PLASTIC};
use super::{inch_options, metric_options, METRIC_LENGTHS};
use crate::catalog::{LengthOption, PartKind};

fn eq(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b.trim())
}

/// (size, nominal Ø mm) pairs of a kind.
fn table(kind: PartKind) -> Vec<(&'static str, f64)> {
    use PartKind::*;
    match kind {
        HexFlangeBolt => ISO4162.iter().map(|r| (r.size, r.d)).collect(),
        ThumbScrew => DIN464.iter().map(|r| (r.size, r.d)).collect(),
        PlasticScrewPan | PlasticScrewCountersunk => PLASTIC.iter().map(|r| (r.size, r.d)).collect(),
        SquareNut => DIN557.iter().map(|r| (r.size, r.d)).collect(),
        SquareNutThin => DIN562.iter().map(|r| (r.size, r.d)).collect(),
        FlangeNut => ISO4161.iter().map(|r| (r.size, r.d)).collect(),
        TSlotNutHammer | TSlotNutBlock => TNUTS.iter().map(|r| (r.size, r.d)).collect(),
        WingNut => DIN315.iter().map(|r| (r.size, r.d)).collect(),
        CapNut => DIN1587.iter().map(|r| (r.size, r.d)).collect(),
        StandoffMaleFemale | StandoffFemaleFemale => STANDOFFS.iter().map(|r| (r.size, r.d)).collect(),
        ThreadedRod => DIN976.iter().map(|r| (r.0, r.1)).collect(),
        ShaftCollar => DIN705.iter().map(|r| (r.size, r.d)).collect(),
        CirclipExternal => DIN471.iter().map(|r| (r.size, r.d1)).collect(),
        CirclipInternal => DIN472.iter().map(|r| (r.size, r.d1)).collect(),
        EClip => DIN6799.iter().map(|r| (r.size, r.d)).collect(),
        UncButtonHeadScrew => UNC_BUTTON.iter().map(|r| (r.size, r.d * IN)).collect(),
        UncFlatHeadScrew => UNC_FLAT.iter().map(|r| (r.size, r.d * IN)).collect(),
        UncNylonLockNut => UNC_LOCKNUTS.iter().map(|r| (r.size, r.d * IN)).collect(),
        _ => Vec::new(),
    }
}

pub fn sizes(kind: PartKind) -> Vec<&'static str> {
    table(kind).into_iter().map(|t| t.0).collect()
}

pub fn nominal_diameter(kind: PartKind, size: &str) -> Option<f64> {
    table(kind).into_iter().find(|t| eq(t.0, size)).map(|t| t.1)
}

pub fn lengths(kind: PartKind, size: &str) -> Vec<LengthOption> {
    use PartKind::*;
    let m = |range: Option<(f64, f64)>, list: &[f64]| range.map(|r| metric_options(r, list)).unwrap_or_default();
    match kind {
        HexFlangeBolt => m(ISO4162.iter().find(|r| eq(r.size, size)).map(|r| r.l), &METRIC_LENGTHS),
        ThumbScrew => m(DIN464.iter().find(|r| eq(r.size, size)).map(|r| r.l), &METRIC_LENGTHS),
        PlasticScrewPan | PlasticScrewCountersunk => m(PLASTIC.iter().find(|r| eq(r.size, size)).map(|r| r.l), &METRIC_LENGTHS),
        StandoffMaleFemale | StandoffFemaleFemale => m(STANDOFFS.iter().find(|r| eq(r.size, size)).map(|r| r.l), &STANDOFF_LENGTHS),
        ThreadedRod => m(DIN976.iter().find(|r| eq(r.0, size)).map(|_| (10.0, 1000.0)), &ROD_LENGTHS),
        UncButtonHeadScrew => UNC_BUTTON.iter().find(|r| eq(r.size, size)).map(|r| inch_options(r.l)).unwrap_or_default(),
        UncFlatHeadScrew => UNC_FLAT.iter().find(|r| eq(r.size, size)).map(|r| inch_options(r.l)).unwrap_or_default(),
        _ => Vec::new(),
    }
}
