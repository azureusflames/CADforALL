//! T-slot nuts for aluminium extrusions (vendor-typical dimensions).
//!
//! Insertion frame: z = 0 at the top of the neck (flush with the slot
//! opening / the extrusion's outer face), the nut hangs toward −Z inside
//! the slot; X across the slot, Y along it.
//!
//! * Hammer head (drop-in): neck + V-shaped body (fits the slot cavity),
//!   two diagonally opposite corners cut off in plan so it turns into the
//!   slot.
//! * Block (slide-in / roll-in): neck + rectangular body with chamfers;
//!   the roll-in spring/ball is not modelled.

use super::shapes::{axial_hole, extrude_on, internal_thread, polygon, tags, tap_drill};
use super::{unknown_size, ThreadMark};
use crate::catalog::{PartKind, PartSpec};
use crate::error::PResult;
use crate::tables::nuts_extra::{TNutRow, TNUTS};
use cad_core::{DVec3, Plane};
use cad_kernel::{BoolOp, Solid};

pub fn row(spec: &PartSpec) -> PResult<TNutRow> {
    TNUTS.iter().copied().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map_or_else(|| unknown_size(spec), Ok)
}

/// Total height below z = 0.
pub fn height(r: &TNutRow) -> f64 {
    r.neck_h + r.body_h
}

fn section(r: &TNutRow, hammer: bool) -> Vec<(f64, f64)> {
    let (n, b) = (r.neck_w / 2.0, r.body_w / 2.0);
    let (z1, z2) = (-r.neck_h, -r.neck_h - r.body_h);
    let half: Vec<(f64, f64)> = if hammer {
        vec![(n, 0.0), (n, z1), (b, z1), (b, z1 - 0.35 * r.body_h), (0.3 * r.body_w, z2)]
    } else {
        let c = 0.15 * r.body_h;
        vec![(n, 0.0), (n, z1), (b - c, z1), (b, z1 - c), (b, z2 + c), (b - c, z2)]
    };
    let mut pts = half.clone();
    pts.extend(half.iter().rev().map(|q| (-q.0, q.1)));
    pts
}

pub fn build(feature: u64, spec: &PartSpec, modeled: bool) -> PResult<(Solid, Vec<ThreadMark>)> {
    let r = row(spec)?;
    let hammer = spec.kind == PartKind::TSlotNutHammer;
    let h = height(&r);
    let half_l = r.len / 2.0;
    let mut body = if hammer {
        let sec = extrude_on(feature, &Plane::XZ, &[polygon(&section(&r, true))], -half_l - 1.0, half_l + 1.0, tags::BODY)?;
        // Plan: rectangle wider than the body (no coplanar sides), length
        // = nut length, corners (+X,+Y) and (−X,−Y) cut at 45°.
        let (w, c) = (r.body_w / 2.0 + 1.0, 0.4 * r.body_w + 1.0);
        let plan = polygon(&[(-w + c, -half_l), (w, -half_l), (w, half_l - c), (w - c, half_l), (-w, half_l), (-w, -half_l + c)]);
        let plan = extrude_on(feature, &Plane::XY, &[plan], -h - 1.0, 1.0, tags::EXTRA)?;
        cad_kernel::boolean(&sec, &plan, BoolOp::Intersection)?
    } else {
        extrude_on(feature, &Plane::XZ, &[polygon(&section(&r, false))], -half_l, half_l, tags::BODY)?
    };
    let rh = tap_drill(r.d, r.pitch) / 2.0;
    body = axial_hole(feature, &body, rh, -h - 1.0, 1.0, false)?;
    if modeled {
        body = internal_thread(feature, &body, r.d, r.pitch, -h, 0.0)?;
    }
    let mark = ThreadMark {
        origin: DVec3::new(0.0, 0.0, -h),
        dir: DVec3::Z,
        radius: rh,
        root_radius: r.d / 2.0,
        length: h,
        pitch: r.pitch,
        internal: true,
        label: format!("M{}x{}", r.d, r.pitch),
    };
    Ok((body, vec![mark]))
}
