//! Flanged hex parts: ISO 4162 hex flange bolt, ISO 4161 hex flange nut.
//!
//! The flange is a body of revolution (rim of thickness c, then a 25° cone
//! up to just inside the hexagon flats); the hexagon (top corners
//! chamfered) starts on the rim height and is united with it.

use super::screws::shank;
use super::shapes::{self, axial_hole, chamfered_hex, external_thread, internal_thread, root_diameter, tap_drill, Profile};
use super::{unknown_size, ThreadMark};
use crate::catalog::PartSpec;
use crate::error::{invalid, PResult};
use crate::tables::nuts_extra::{FlangeNutRow, ISO4161};
use crate::tables::screws::{hex_bolt_b, threaded_length};
use crate::tables::screws_extra::{FlangeBoltRow, ISO4162};
use cad_core::DVec3;
use cad_kernel::{BoolOp, Solid};

pub fn bolt_row(spec: &PartSpec) -> PResult<FlangeBoltRow> {
    ISO4162.iter().copied().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map_or_else(|| unknown_size(spec), Ok)
}

pub fn nut_row(spec: &PartSpec) -> PResult<FlangeNutRow> {
    ISO4161.iter().copied().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map_or_else(|| unknown_size(spec), Ok)
}

/// Cone height above the rim: 25° from the rim Ø to 0.45 s, at most
/// `max_h`.
fn cone(dc: f64, s: f64, max_h: f64) -> (f64, f64) {
    let r_top = 0.45 * s;
    (((dc / 2.0 - r_top) * 25f64.to_radians().tan()).min(max_h).max(0.05), r_top)
}

/// Thread length of a flange bolt (ISO 4014 rule).
pub fn bolt_thread_length(r: &FlangeBoltRow, l: f64) -> f64 {
    threaded_length(hex_bolt_b(r.d, l), r.d, l).min(l)
}

/// ISO 4162 bolt: flange bearing face at z = 0, head up, shank to z = −l.
pub fn build_bolt(feature: u64, spec: &PartSpec, modeled: bool) -> PResult<(Solid, Vec<ThreadMark>)> {
    let r = bolt_row(spec)?;
    let l = spec.length;
    let rr = root_diameter(r.d, r.pitch) / 2.0;
    let tip_c = (r.d / 2.0 - rr).max(0.05);
    if l <= 2.0 * tip_c {
        return invalid("bolt too short");
    }
    let (hc, r_top) = cone(r.dc, r.s, 0.5 * r.k - r.c);
    let p = shank(l, r.d, tip_c, 0.0).line(r.dc / 2.0, 0.0).line(r.dc / 2.0, r.c).line(r_top, r.c + hc).line(0.0, r.c + hc);
    let base = shapes::revolve(feature, p)?;
    let hex = chamfered_hex(feature, r.s, r.c, r.k, false, true)?;
    let mut solid = cad_kernel::boolean(&base, &hex, BoolOp::Union)?;
    let lt = bolt_thread_length(&r, l);
    if modeled {
        solid = external_thread(feature, &solid, r.d, r.pitch, -l, lt.min(l - 0.3 * r.pitch), true)?;
    }
    let mark = ThreadMark {
        origin: DVec3::new(0.0, 0.0, -l),
        dir: DVec3::Z,
        radius: r.d / 2.0,
        root_radius: rr,
        length: lt,
        pitch: r.pitch,
        internal: false,
        label: format!("{}x{}", r.size, r.pitch),
    };
    Ok((solid, vec![mark]))
}

/// ISO 4161 nut: flange bearing face at z = 0, nut toward +Z.
pub fn build_nut(feature: u64, spec: &PartSpec, modeled: bool) -> PResult<(Solid, Vec<ThreadMark>)> {
    let r = nut_row(spec)?;
    let (hc, r_top) = cone(r.dc, r.s, 0.5 * r.m - r.c);
    let p = Profile::start(0.0, 0.0).line(r.dc / 2.0, 0.0).line(r.dc / 2.0, r.c).line(r_top, r.c + hc).line(0.0, r.c + hc);
    let base = shapes::revolve(feature, p)?;
    let hex = chamfered_hex(feature, r.s, r.c, r.m, false, true)?;
    let mut body = cad_kernel::boolean(&base, &hex, BoolOp::Union)?;
    let rh = tap_drill(r.d, r.pitch) / 2.0;
    body = axial_hole(feature, &body, rh, -1.0, r.m + 1.0, false)?;
    if modeled {
        body = internal_thread(feature, &body, r.d, r.pitch, 0.0, r.m)?;
    }
    let mark = ThreadMark {
        origin: DVec3::ZERO,
        dir: DVec3::Z,
        radius: rh,
        root_radius: r.d / 2.0,
        length: r.m,
        pitch: r.pitch,
        internal: true,
        label: format!("{}x{}", r.size, r.pitch),
    };
    Ok((body, vec![mark]))
}
