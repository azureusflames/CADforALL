//! Human-readable key dimensions of a part (library preview / automation).

use crate::build::{bearings, inserts, nuts, pins, screws, washers};
use crate::catalog::{PartKind, PartSpec};
use crate::error::PResult;
use crate::tables::misc::clearance_hole;
use serde::{Deserialize, Serialize};

/// One "label: value" line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfoLine {
    pub label: String,
    /// Value in mm (None for text-only lines).
    pub mm: Option<f64>,
    pub text: String,
}

pub(crate) fn mm(label: &str, v: f64) -> InfoLine {
    InfoLine { label: label.into(), mm: Some(v), text: format!("{:.3} mm", v).replace(".000 mm", " mm") }
}

/// Key dimensions + useful hole sizes of `spec`.
pub fn part_info(spec: &PartSpec) -> PResult<Vec<InfoLine>> {
    use PartKind::*;
    let mut v = Vec::new();
    match spec.kind {
        SocketHeadCapScrew | HexBolt | HexScrew | ButtonHeadScrew | CountersunkScrew | SetScrew | UncSocketHeadCapScrew
        | UncButtonHeadScrew | UncFlatHeadScrew => {
            let r = screws::row(spec)?;
            v.push(mm("Thread Ø", r.d));
            v.push(mm("Pitch", r.pitch));
            match spec.kind {
                HexBolt | HexScrew => {
                    v.push(mm("Across flats", r.head));
                    v.push(mm("Head height", r.k));
                }
                SetScrew => {
                    v.push(mm("Point Ø", r.head));
                    v.push(mm("Hex key", r.key));
                }
                _ => {
                    v.push(mm("Head Ø", r.head));
                    v.push(mm("Head height", r.k));
                    v.push(mm("Hex key", r.key));
                }
            }
            if spec.kind != SetScrew {
                v.push(mm("Thread length", screws::thread_length(spec, &r)));
            }
            if let Some(c) = clearance_hole(r.d) {
                v.push(mm("Clearance hole (ISO 273)", c));
            }
            v.push(mm("Tap drill", crate::build::shapes::tap_drill(r.d, r.pitch)));
            crate::info_extra::hole_heads(spec.kind, r.d, &mut v);
        }
        HexNut | NylonLockNut | UncHexNut | UncNylonLockNut => {
            let r = nuts::row(spec)?;
            v.push(mm("Thread Ø", r.d));
            v.push(mm("Across flats", r.s));
            v.push(mm("Height", r.h));
        }
        FlatWasher | SpringWasher | SaeFlatWasher => {
            let r = washers::row(spec)?;
            v.push(mm("Inner Ø", r.d1));
            v.push(mm("Outer Ø", r.d2));
            v.push(mm("Thickness", r.h));
        }
        HeatSetInsert => {
            let r = inserts::row(spec)?;
            v.push(mm("Outer Ø", r.od));
            v.push(mm("Hole Ø in the print", r.hole));
            v.push(mm("Min. boss Ø", r.boss));
        }
        BallBearing => {
            let r = bearings::row(spec)?;
            v.push(mm("Bore d", r.d));
            v.push(mm("Outer Ø D", r.od));
            v.push(mm("Width B", r.b));
        }
        DowelPin => {
            let r = pins::row(spec)?;
            v.push(mm("Ø (m6)", r.d));
            v.push(mm("Chamfer", r.c));
        }
        _ => crate::info_extra::lines(spec, &mut v)?,
    }
    Ok(v)
}
