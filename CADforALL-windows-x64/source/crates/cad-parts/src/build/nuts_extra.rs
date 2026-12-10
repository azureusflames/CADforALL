//! Square nuts (DIN 557 / 562), domed cap nuts (DIN 1587), wing nuts
//! (DIN 315). Bottom (bearing) face at z = 0, nut toward +Z.

use super::shapes::{self, axial_hole, chamfered_hex, extrude_on, internal_thread, polygon, tags, tap_drill, Profile};
use super::{unknown_size, ThreadMark};
use crate::catalog::{PartKind, PartSpec};
use crate::error::PResult;
use crate::tables::nuts_extra::{CapRow, SquareRow, WingRow, DIN1587, DIN315, DIN557, DIN562};
use cad_core::{DVec3, Plane};
use cad_kernel::{BoolOp, Solid};

fn find<T: Copy>(t: &[T], size: &str, key: impl Fn(&T) -> &'static str) -> Option<T> {
    t.iter().copied().find(|r| key(r).eq_ignore_ascii_case(size.trim()))
}

pub fn square_row(spec: &PartSpec) -> PResult<SquareRow> {
    let t: &[SquareRow] = if spec.kind == PartKind::SquareNut { &DIN557 } else { &DIN562 };
    find(t, &spec.size, |r| r.size).map_or_else(|| unknown_size(spec), Ok)
}

pub fn cap_row(spec: &PartSpec) -> PResult<CapRow> {
    find(&DIN1587, &spec.size, |r| r.size).map_or_else(|| unknown_size(spec), Ok)
}

pub fn wing_row(spec: &PartSpec) -> PResult<WingRow> {
    find(&DIN315, &spec.size, |r| r.size).map_or_else(|| unknown_size(spec), Ok)
}

fn mark(size: &str, d: f64, pitch: f64, length: f64) -> ThreadMark {
    ThreadMark {
        origin: DVec3::ZERO,
        dir: DVec3::Z,
        radius: tap_drill(d, pitch) / 2.0,
        root_radius: d / 2.0,
        length,
        pitch,
        internal: true,
        label: format!("{size}x{pitch}"),
    }
}

/// Through-tapped body: plain tap-drill hole (+ modeled thread).
fn tap_through(feature: u64, body: &Solid, d: f64, pitch: f64, h: f64, modeled: bool) -> PResult<Solid> {
    let mut b = axial_hole(feature, body, tap_drill(d, pitch) / 2.0, -1.0, h + 1.0, false)?;
    if modeled {
        b = internal_thread(feature, &b, d, pitch, 0.0, h)?;
    }
    Ok(b)
}

pub fn build_square(feature: u64, spec: &PartSpec, modeled: bool) -> PResult<(Solid, Vec<ThreadMark>)> {
    let r = square_row(spec)?;
    let a = r.s / 2.0;
    let body = extrude_on(feature, &Plane::XY, &[polygon(&[(-a, -a), (a, -a), (a, a), (-a, a)])], 0.0, r.m, tags::EXTRA)?;
    let body = tap_through(feature, &body, r.d, r.pitch, r.m, modeled)?;
    Ok((body, vec![mark(r.size, r.d, r.pitch, r.m)]))
}

/// Hexagon (bottom chamfered) + cylinder and hemispherical dome; blind
/// tapped hole of depth t with a drill point.
pub fn build_cap(feature: u64, spec: &PartSpec, modeled: bool) -> PResult<(Solid, Vec<ThreadMark>)> {
    let r = cap_row(spec)?;
    let hex = chamfered_hex(feature, r.s, 0.0, r.m, true, false)?;
    let rk = r.dk / 2.0;
    let p = Profile::start(0.0, 0.5 * r.m).line(rk, 0.5 * r.m).line(rk, r.h - rk).arc(0.0, r.h, (0.0, r.h - rk), true);
    let dome = shapes::retag(&shapes::revolve(feature, p)?, feature, tags::EXTRA);
    let mut body = cad_kernel::boolean(&hex, &dome, BoolOp::Union)?;
    body = axial_hole(feature, &body, tap_drill(r.d, r.pitch) / 2.0, -1.0, r.t, true)?;
    let lt = r.t - r.pitch;
    if modeled {
        body = internal_thread(feature, &body, r.d, r.pitch, 0.0, lt)?;
    }
    Ok((body, vec![mark(r.size, r.d, r.pitch, lt)]))
}

/// Tapered round hub + two flat wings (outline chamfered; DIN 315 wings
/// are rounded).
pub fn build_wing(feature: u64, spec: &PartSpec, modeled: bool) -> PResult<(Solid, Vec<ThreadMark>)> {
    let r = wing_row(spec)?;
    let (d1, m, e, h) = (r.d1, r.m, r.e, r.h);
    let rb = d1 / 2.0;
    let p = Profile::start(0.0, 0.0).line(rb, 0.0).line(0.7 * rb, m).line(0.0, m);
    let hub = shapes::revolve(feature, p)?;
    let right = [
        (0.3 * d1, 0.3 * m),
        (0.42 * d1, 0.3 * m),
        (e / 2.0, 0.55 * h),
        (e / 2.0, 0.8 * h),
        (e / 2.0 - 0.1 * e, h),
        (e / 2.0 - 0.3 * e, h),
        (0.3 * d1, 0.85 * m),
    ];
    let left: Vec<(f64, f64)> = right.iter().rev().map(|q| (-q.0, q.1)).collect();
    let wings = extrude_on(feature, &Plane::XZ, &[polygon(&right), polygon(&left)], -r.g / 2.0, r.g / 2.0, tags::EXTRA)?;
    let body = cad_kernel::boolean(&hub, &wings, BoolOp::Union)?;
    let body = tap_through(feature, &body, r.d, r.pitch, m, modeled)?;
    Ok((body, vec![mark(r.size, r.d, r.pitch, m)]))
}
