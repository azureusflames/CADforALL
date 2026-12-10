//! Hex standoffs (male–female, female–female) and DIN 976 threaded rod.
//!
//! Insertion frames: standoffs sit on the face — the hex body's bottom
//! (the male stud's shoulder) at z = 0, body toward +Z, the male stud
//! toward −Z into the face. Threaded rod like a dowel pin: top end at
//! z = 0, rod toward −Z.

use super::screws::shank;
use super::shapes::{self, axial_hole, chamfered_hex, external_thread, internal_thread, root_diameter, tap_drill, Profile};
use super::{unknown_size, ThreadMark};
use crate::catalog::{PartKind, PartSpec};
use crate::error::{invalid, PResult};
use crate::tables::hardware::{StandoffRow, DIN976, STANDOFFS};
use cad_core::DVec3;
use cad_kernel::{BoolOp, Solid};

pub fn row(spec: &PartSpec) -> PResult<StandoffRow> {
    STANDOFFS.iter().copied().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map_or_else(|| unknown_size(spec), Ok)
}

pub fn rod_row(spec: &PartSpec) -> PResult<(&'static str, f64, f64)> {
    DIN976.iter().copied().find(|r| r.0.eq_ignore_ascii_case(spec.size.trim())).map_or_else(|| unknown_size(spec), Ok)
}

/// Depth of the female thread from the top of a male–female standoff.
pub fn female_depth(r: &StandoffRow, l: f64) -> f64 {
    (0.75 * l).min(2.0 * r.d + 1.0)
}

fn label(size: &str, pitch: f64) -> String {
    format!("{size}x{pitch}")
}

pub fn build_standoff(feature: u64, spec: &PartSpec, modeled: bool) -> PResult<(Solid, Vec<ThreadMark>)> {
    let r = row(spec)?;
    let l = spec.length;
    if l < 1.0 {
        return invalid("standoff too short");
    }
    let rh = tap_drill(r.d, r.pitch) / 2.0;
    let rr = root_diameter(r.d, r.pitch) / 2.0;
    let mut body = chamfered_hex(feature, r.s, 0.0, l, true, true)?;
    let mut marks = Vec::new();
    if spec.kind == PartKind::StandoffMaleFemale {
        let tip_c = (r.d / 2.0 - rr).max(0.05);
        let z1 = 0.5 * l.min(2.0);
        let stud = shapes::retag(&shapes::revolve(feature, shank(r.stud, r.d, tip_c, z1).line(0.0, z1))?, feature, shapes::tags::EXTRA);
        body = cad_kernel::boolean(&body, &stud, BoolOp::Union)?;
        let t = female_depth(&r, l);
        body = axial_hole(feature, &body, rh, l - t, l + 1.0, false)?;
        if modeled {
            body = external_thread(feature, &body, r.d, r.pitch, -r.stud, r.stud - 0.5 * r.pitch, false)?;
            body = internal_thread(feature, &body, r.d, r.pitch, l - t + r.pitch, l)?;
        }
        marks.push(ThreadMark {
            origin: DVec3::new(0.0, 0.0, -r.stud),
            dir: DVec3::Z,
            radius: r.d / 2.0,
            root_radius: rr,
            length: r.stud,
            pitch: r.pitch,
            internal: false,
            label: label(r.size, r.pitch),
        });
        marks.push(ThreadMark {
            origin: DVec3::new(0.0, 0.0, l),
            dir: DVec3::NEG_Z,
            radius: rh,
            root_radius: r.d / 2.0,
            length: t,
            pitch: r.pitch,
            internal: true,
            label: label(r.size, r.pitch),
        });
    } else {
        body = axial_hole(feature, &body, rh, -1.0, l + 1.0, false)?;
        if modeled {
            body = internal_thread(feature, &body, r.d, r.pitch, 0.0, l)?;
        }
        marks.push(ThreadMark {
            origin: DVec3::ZERO,
            dir: DVec3::Z,
            radius: rh,
            root_radius: r.d / 2.0,
            length: l,
            pitch: r.pitch,
            internal: true,
            label: label(r.size, r.pitch),
        });
    }
    Ok((body, marks))
}

/// Threaded rod from z = 0 down to z = −l, both ends chamfered.
pub fn build_rod(feature: u64, spec: &PartSpec, modeled: bool) -> PResult<(Solid, Vec<ThreadMark>)> {
    let (size, d, pitch) = rod_row(spec)?;
    let l = spec.length;
    let rd = d / 2.0;
    let rr = root_diameter(d, pitch) / 2.0;
    let c = (rd - rr).max(0.05);
    if l <= 3.0 * c {
        return invalid("rod too short");
    }
    let p = Profile::start(0.0, 0.0).line(rd - c, 0.0).line(rd, -c).line(rd, -l + c).line(rd - c, -l).line(0.0, -l);
    let mut body = shapes::revolve(feature, p)?;
    if modeled {
        body = external_thread(feature, &body, d, pitch, -l, l + 0.5 * pitch, false)?;
    }
    let mark = ThreadMark {
        origin: DVec3::new(0.0, 0.0, -l),
        dir: DVec3::Z,
        radius: rd,
        root_radius: rr,
        length: l,
        pitch,
        internal: false,
        label: label(size, pitch),
    };
    Ok((body, vec![mark]))
}
