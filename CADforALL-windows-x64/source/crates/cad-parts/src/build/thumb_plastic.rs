//! DIN 464 knurled thumb screws and self-tapping screws for plastics
//! (pan / 90° countersunk head, PT-style 30° thread).
//!
//! Frames as the other screws: head bearing face at z = 0 (countersunk:
//! head top at z = 0), shank to z = −l. Thumb screw knurl not modelled
//! (plain chamfered cylinder). Plastic screws: the Torx recess is shown as
//! a hex socket; modeled threads use a 30° symmetric flank of depth
//! 0.15 d (approximation of PT / Plastite forms).

use super::screws::shank;
use super::shapes::{self, cut_socket, external_thread, external_thread_form, root_diameter};
use super::{unknown_size, ThreadMark};
use crate::catalog::{PartKind, PartSpec};
use crate::error::{invalid, PResult};
use crate::tables::screws::threaded_length;
use crate::tables::screws_extra::{PlasticRow, ThumbRow, DIN464, PLASTIC};
use cad_core::DVec3;
use cad_kernel::Solid;
use cad_mech::thread::ThreadForm;

pub fn thumb_row(spec: &PartSpec) -> PResult<ThumbRow> {
    DIN464.iter().copied().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map_or_else(|| unknown_size(spec), Ok)
}

pub fn plastic_row(spec: &PartSpec) -> PResult<PlasticRow> {
    PLASTIC.iter().copied().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map_or_else(|| unknown_size(spec), Ok)
}

/// Thread depth of the plastic-screw form (radial).
pub fn plastic_depth(d: f64) -> f64 {
    0.15 * d
}

/// Thread length of a thumb screw (DIN 464 b; fully threaded when short).
pub fn thumb_thread_length(r: &ThumbRow, l: f64) -> f64 {
    threaded_length(r.b, r.d, l).min(l)
}

pub fn build_thumb(feature: u64, spec: &PartSpec, modeled: bool) -> PResult<(Solid, Vec<ThreadMark>)> {
    let r = thumb_row(spec)?;
    let l = spec.length;
    let rr = root_diameter(r.d, r.pitch) / 2.0;
    let tip_c = (r.d / 2.0 - rr).max(0.05);
    if l <= 2.0 * tip_c {
        return invalid("screw too short");
    }
    let (rk, c) = (r.dk / 2.0, 0.04 * r.dk);
    let p = shank(l, r.d, tip_c, 0.0)
        .line(r.ds / 2.0, 0.0)
        .line(r.ds / 2.0, r.k)
        .line(rk - c, r.k)
        .line(rk, r.k + c)
        .line(rk, r.h - c)
        .line(rk - c, r.h)
        .line(0.0, r.h);
    let mut solid = shapes::revolve(feature, p)?;
    let lt = thumb_thread_length(&r, l);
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

pub fn build_plastic(feature: u64, spec: &PartSpec, modeled: bool) -> PResult<(Solid, Vec<ThreadMark>)> {
    let r = plastic_row(spec)?;
    let l = spec.length;
    let d = r.d;
    let tip_c = 0.35 * d;
    let csk = spec.kind == PartKind::PlasticScrewCountersunk;
    let kc = (r.csk_dk - d) / 2.0; // 90° head height
    if l <= tip_c + if csk { kc } else { 0.0 } + 0.5 {
        return invalid("screw too short");
    }
    let solid = if csk {
        let rk = r.csk_dk / 2.0;
        let rim = 0.02 * kc;
        let p = shank(l, d, tip_c, -kc).line(rk - rim, -rim).line(rk - rim, 0.0).line(0.0, 0.0);
        cut_socket(feature, &shapes::revolve(feature, p)?, r.recess, 0.5 * kc, 0.0, true)?
    } else {
        let (rk, k) = (r.pan_dk / 2.0, r.pan_k);
        let p = shank(l, d, tip_c, 0.0).line(rk, 0.0).line(rk, 0.5 * k).line(0.85 * rk, 0.9 * k).line(0.65 * rk, k).line(0.0, k);
        cut_socket(feature, &shapes::revolve(feature, p)?, r.recess, 0.5 * k, k, true)?
    };
    let lt = l - if csk { kc } else { 0.0 };
    let depth = plastic_depth(d);
    let mut solid = solid;
    if modeled {
        let form = ThreadForm::Custom { angle: 30f64.to_radians(), depth };
        solid = external_thread_form(feature, &solid, form, d, r.pitch, -l, lt - 0.3 * r.pitch, true)?;
    }
    let mark = ThreadMark {
        origin: DVec3::new(0.0, 0.0, -l),
        dir: DVec3::Z,
        radius: d / 2.0,
        root_radius: d / 2.0 - depth,
        length: lt,
        pitch: r.pitch,
        internal: false,
        label: format!("PT {}x{}", r.size, r.pitch),
    };
    Ok((solid, vec![mark]))
}
