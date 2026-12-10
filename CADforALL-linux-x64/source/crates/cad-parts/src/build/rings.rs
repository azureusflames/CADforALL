//! Retaining rings: DIN 471 / 472 circlips and DIN 6799 E-clips.
//!
//! Flat rings extruded from one planar outline (z = 0 … s, bottom face at
//! z = 0 like washers). Circlips: constant section width b (the real ring
//! tapers), two lugs of radial height a at the gap with holes Ø d5,
//! modelled at the *free* diameter d3. E-clip: C-ring of OD d2 around the
//! groove Ø d with a mouth of width a (the three prongs are simplified).

use super::shapes::{circle, extrude_on, retag, tags, Profile};
use super::unknown_size;
use crate::catalog::{PartKind, PartSpec};
use crate::error::PResult;
use crate::tables::hardware::{CirclipRow, EClipRow, DIN471, DIN472, DIN6799};
use cad_core::{DVec2, Plane};
use cad_kernel::{BoolOp, Solid};

pub fn circlip_row(spec: &PartSpec) -> PResult<CirclipRow> {
    let t: &[CirclipRow] = if spec.kind == PartKind::CirclipExternal { &DIN471 } else { &DIN472 };
    t.iter().copied().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map_or_else(|| unknown_size(spec), Ok)
}

pub fn eclip_row(spec: &PartSpec) -> PResult<EClipRow> {
    DIN6799.iter().copied().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map_or_else(|| unknown_size(spec), Ok)
}

fn polar(r: f64, a: f64) -> (f64, f64) {
    let p = DVec2::from_angle(a) * r;
    (p.x, p.y)
}

/// Path helper: line to polar point.
fn lp(p: Profile, r: f64, a: f64) -> Profile {
    let q = polar(r, a);
    p.line(q.0, q.1)
}

/// Path helper: arc about the origin to polar point.
fn ap(p: Profile, r: f64, a: f64, ccw: bool) -> Profile {
    let q = polar(r, a);
    p.arc(q.0, q.1, (0.0, 0.0), ccw)
}

pub fn build_circlip(feature: u64, spec: &PartSpec) -> PResult<Solid> {
    let r = circlip_row(spec)?;
    let external = spec.kind == PartKind::CirclipExternal;
    // Ring between r_in and r_out; lugs between r_lug_in and r_lug_out.
    let (r_in, r_out, l_in, l_out) =
        if external { (r.d3 / 2.0, r.d3 / 2.0 + r.b, r.d3 / 2.0, r.d3 / 2.0 + r.a) } else { (r.d3 / 2.0 - r.b, r.d3 / 2.0, r.d3 / 2.0 - r.a, r.d3 / 2.0) };
    let rh = (l_in + l_out) / 2.0;
    let g = (0.3 * r.d5 + 0.15) / rh; // half gap angle
    let tl = (r.d5 + r.b) / rh; // lug angular width
    let tau = std::f64::consts::TAU;
    let (a1, a2, a3, a4) = (g, g + tl, tau - g - tl, tau - g);
    let s = polar(l_in, a1);
    let mut p = Profile::start(s.0, s.1);
    if external {
        p = lp(p, l_out, a1);
        p = ap(p, l_out, a2, true);
        p = lp(p, r_out, a2);
        p = ap(p, r_out, a3, true);
        p = lp(p, l_out, a3);
        p = ap(p, l_out, a4, true);
        p = lp(p, r_in, a4);
        p = ap(p, r_in, a1, false);
    } else {
        p = lp(p, l_out, a1);
        p = ap(p, l_out, a4, true);
        p = lp(p, l_in, a4);
        p = ap(p, l_in, a3, false);
        p = lp(p, r_in, a3);
        p = ap(p, r_in, a2, false);
        p = lp(p, l_in, a2);
        p = ap(p, l_in, a1, false);
    }
    let ring = extrude_on(feature, &Plane::XY, &[p.region()], 0.0, r.s, tags::BODY)?;
    let am = (a1 + a2) / 2.0;
    let (h1, h2) = (polar(rh, am), polar(rh, -am));
    let holes = cad_kernel::extrude(feature, &Plane::XY, &[circle(h1.0, h1.1, r.d5 / 2.0), circle(h2.0, h2.1, r.d5 / 2.0)], Plane::XY.normal, -1.0, r.s + 1.0, 0.0)?;
    let holes = retag(&holes, feature, tags::EXTRA);
    Ok(cad_kernel::boolean(&ring, &holes, BoolOp::Difference)?)
}

pub fn build_eclip(feature: u64, spec: &PartSpec) -> PResult<Solid> {
    let r = eclip_row(spec)?;
    let (ro, ri, w) = (r.od / 2.0, r.d / 2.0, r.a / 2.0);
    let ao = (w / ro).asin();
    let ai = (w / ri).asin();
    let s = polar(ro, ao);
    let mut p = Profile::start(s.0, s.1);
    p = ap(p, ro, -ao, true);
    p = lp(p, ri, -ai);
    p = ap(p, ri, ai, false);
    let p = lp(p, ro, ao);
    extrude_on(feature, &Plane::XY, &[p.region()], 0.0, r.s, tags::BODY)
}
