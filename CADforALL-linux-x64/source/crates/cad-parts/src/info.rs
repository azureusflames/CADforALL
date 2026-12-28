//! Human-readable key dimensions of a part (library preview / automation),
//! including counterbore / countersink hints from the Hole feature tables.

use crate::build::shapes::tap_drill;
use crate::build::{
    bearings, collar, flanged, inserts, nuts, nuts_extra, pins, rings, screws, standoffs, thumb_plastic, tnuts, washers,
};
use crate::catalog::{PartKind, PartSpec};
use crate::error::PResult;
use crate::tables::misc::clearance_hole;
use crate::tables::screws_extra::plastic_pilot_hole;
use cad_mech::hole::{counterbore, countersink, ScrewHead};
use serde::{Deserialize, Serialize};

/// One "label: value" line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InfoLine {
    pub label: String,
    /// Value in mm (None for text-only lines).
    pub mm: Option<f64>,
    pub text: String,
}

fn mm(label: &str, v: f64) -> InfoLine {
    InfoLine { label: label.into(), mm: Some(v), text: format!("{:.3} mm", v).replace(".000 mm", " mm") }
}

fn text(label: &str, t: String) -> InfoLine {
    InfoLine { label: label.into(), mm: None, text: t }
}

/// Thread Ø, pitch, clearance hole and tap drill of a metric thread.
fn thread(v: &mut Vec<InfoLine>, d: f64, pitch: f64) {
    v.push(mm("Thread Ø", d));
    v.push(mm("Pitch", pitch));
    if let Some(c) = clearance_hole(d) {
        v.push(mm("Clearance hole (ISO 273)", c));
    }
    v.push(mm("Tap drill", tap_drill(d, pitch)));
}

/// Counterbore / countersink for the screw's head (Hole feature tables:
/// DIN 974-1 / ISO 15065 / ASME B18.3).
fn hole_heads(kind: PartKind, d: f64, v: &mut Vec<InfoLine>) {
    use PartKind::*;
    let cb = match kind {
        SocketHeadCapScrew => counterbore(ScrewHead::SocketHead, d, false),
        UncSocketHeadCapScrew => counterbore(ScrewHead::SocketHead, d, true),
        ButtonHeadScrew => counterbore(ScrewHead::ButtonHead, d, false),
        _ => None,
    };
    if let Some(c) = cb {
        v.push(mm("Counterbore Ø", c.diameter));
        v.push(mm("Counterbore depth", c.depth));
    }
    let ck = match kind {
        CountersunkScrew => countersink(d, false),
        UncFlatHeadScrew => countersink(d, true),
        _ => None,
    };
    if let Some(c) = ck {
        v.push(mm("Countersink Ø", c.diameter));
        v.push(text("Countersink angle", format!("{:.0}°", c.angle.to_degrees())));
    }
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
            v.push(mm("Tap drill", tap_drill(r.d, r.pitch)));
            hole_heads(spec.kind, r.d, &mut v);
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
        HexFlangeBolt => {
            let r = flanged::bolt_row(spec)?;
            thread(&mut v, r.d, r.pitch);
            v.push(mm("Across flats", r.s));
            v.push(mm("Flange Ø", r.dc));
            v.push(mm("Head height", r.k));
            v.push(mm("Thread length", flanged::bolt_thread_length(&r, spec.length)));
        }
        FlangeNut => {
            let r = flanged::nut_row(spec)?;
            thread(&mut v, r.d, r.pitch);
            v.push(mm("Across flats", r.s));
            v.push(mm("Flange Ø", r.dc));
            v.push(mm("Height", r.m));
        }
        ThumbScrew => {
            let r = thumb_plastic::thumb_row(spec)?;
            thread(&mut v, r.d, r.pitch);
            v.push(mm("Knurl Ø", r.dk));
            v.push(mm("Collar Ø", r.ds));
            v.push(mm("Head height", r.h));
            v.push(mm("Thread length", thumb_plastic::thumb_thread_length(&r, spec.length)));
        }
        PlasticScrewPan | PlasticScrewCountersunk => {
            let r = thumb_plastic::plastic_row(spec)?;
            v.push(mm("Thread Ø", r.d));
            v.push(mm("Pitch (approx.)", r.pitch));
            if spec.kind == PlasticScrewPan {
                v.push(mm("Head Ø", r.pan_dk));
                v.push(mm("Head height", r.pan_k));
            } else {
                v.push(mm("Head Ø (90°)", r.csk_dk));
            }
            v.push(mm("Pilot hole in plastic (≈0.8 d)", plastic_pilot_hole(r.d)));
            v.push(mm("Clearance hole (d + 0.4)", ((r.d + 0.4) * 10.0).round() / 10.0));
            v.push(text("Note", "PT-style approximation; check the supplier sheet".into()));
        }
        SquareNut | SquareNutThin => {
            let r = nuts_extra::square_row(spec)?;
            thread(&mut v, r.d, r.pitch);
            v.push(mm("Width (square)", r.s));
            v.push(mm("Height", r.m));
        }
        CapNut => {
            let r = nuts_extra::cap_row(spec)?;
            thread(&mut v, r.d, r.pitch);
            v.push(mm("Across flats", r.s));
            v.push(mm("Height", r.h));
            v.push(mm("Thread depth", r.t));
        }
        WingNut => {
            let r = nuts_extra::wing_row(spec)?;
            thread(&mut v, r.d, r.pitch);
            v.push(mm("Wing span", r.e));
            v.push(mm("Height", r.h));
        }
        TSlotNutHammer | TSlotNutBlock => {
            let r = tnuts::row(spec)?;
            thread(&mut v, r.d, r.pitch);
            v.push(mm("Profile slot width", r.slot));
            v.push(mm("Body width", r.body_w));
            v.push(mm("Length", r.len));
            v.push(mm("Height below face", tnuts::height(&r)));
            v.push(text("Note", "vendor-typical; check the extrusion's slot drawing".into()));
        }
        StandoffMaleFemale | StandoffFemaleFemale => {
            let r = standoffs::row(spec)?;
            thread(&mut v, r.d, r.pitch);
            v.push(mm("Across flats", r.s));
            v.push(mm("Body length", spec.length));
            if spec.kind == StandoffMaleFemale {
                v.push(mm("Male stud length", r.stud));
                v.push(mm("Female thread depth", standoffs::female_depth(&r, spec.length)));
            }
        }
        ThreadedRod => {
            let (_, d, p) = standoffs::rod_row(spec)?;
            thread(&mut v, d, p);
        }
        ShaftCollar => {
            let r = collar::row(spec)?;
            v.push(mm("Bore", r.d));
            v.push(mm("Outer Ø", r.od));
            v.push(mm("Width", r.b));
            v.push(text("Set screw", format!("ISO 4026 M{}", r.screw.0)));
        }
        CirclipExternal | CirclipInternal => {
            let r = rings::circlip_row(spec)?;
            let what = if spec.kind == CirclipExternal { "Shaft Ø" } else { "Bore Ø" };
            v.push(mm(what, r.d1));
            v.push(mm("Groove Ø", r.d2));
            v.push(mm("Groove width", r.m));
            v.push(mm("Min. groove-to-end distance", r.n));
            v.push(mm("Ring thickness", r.s));
            v.push(mm("Free Ø", r.d3));
        }
        EClip => {
            let r = rings::eclip_row(spec)?;
            v.push(mm("Groove Ø", r.d));
            v.push(mm("Groove width", r.m));
            v.push(text("Shaft Ø", format!("{} – {} mm", r.shaft.0, r.shaft.1)));
            v.push(mm("Outer Ø", r.od));
            v.push(mm("Thickness", r.s));
            v.push(mm("Min. groove-to-end distance", r.n));
        }
    }
    Ok(v)
}
