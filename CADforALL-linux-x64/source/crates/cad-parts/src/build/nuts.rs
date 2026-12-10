//! Nuts: ISO 4032 hex nut, ISO 7040 nylon insert lock nut, inch hex and
//! nylon lock nuts.

use super::shapes::{self, chamfered_hex, internal_thread, tap_drill, Profile};
use super::{unknown_size, ThreadMark};
use crate::catalog::{PartKind, PartSpec};
use crate::error::PResult;
use crate::tables::imperial::{IN, UNC_LOCKNUTS, UNC_NUTS};
use crate::tables::nuts_washers::{find_nut, NutRow, ISO4032, ISO7040};
use cad_core::DVec3;
use cad_kernel::{BoolOp, Solid};

pub fn row(spec: &PartSpec) -> PResult<NutRow> {
    let r = match spec.kind {
        PartKind::HexNut => find_nut(&ISO4032, &spec.size),
        PartKind::NylonLockNut => find_nut(&ISO7040, &spec.size),
        PartKind::UncNylonLockNut => UNC_LOCKNUTS.iter().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map(|u| NutRow {
            size: u.size,
            d: u.d * IN,
            pitch: IN / u.tpi,
            s: u.f * IN,
            m: u.m * IN,
            h: u.h * IN,
        }),
        _ => UNC_NUTS.iter().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map(|u| NutRow {
            size: u.size,
            d: u.d * IN,
            pitch: IN / u.tpi,
            s: u.f * IN,
            m: u.h * IN,
            h: u.h * IN,
        }),
    };
    r.map_or_else(|| unknown_size(spec), Ok)
}

pub fn build(feature: u64, spec: &PartSpec, modeled: bool) -> PResult<(Solid, Vec<ThreadMark>)> {
    let r = row(spec)?;
    let lock = matches!(spec.kind, PartKind::NylonLockNut | PartKind::UncNylonLockNut);
    let mut body = chamfered_hex(feature, r.s, 0.0, r.m, true, !lock)?;
    if lock {
        // Nylon collar: Ø ≈ 0.9 s, from inside the hexagon up to h, with a
        // 45° top edge.
        let rc = 0.45 * r.s;
        let e = 0.25 * (r.h - r.m);
        let p = Profile::start(0.0, 0.5 * r.m).line(rc, 0.5 * r.m).line(rc, r.h - e).line(rc - e, r.h).line(0.0, r.h);
        let collar = shapes::retag(&shapes::revolve(feature, p)?, feature, 500);
        body = cad_kernel::boolean(&body, &collar, BoolOp::Union)?;
    }
    let rh = tap_drill(r.d, r.pitch) / 2.0;
    let hole = Profile::start(0.0, -1.0).line(rh, -1.0).line(rh, r.h + 1.0).line(0.0, r.h + 1.0);
    let hole = shapes::retag(&shapes::revolve(feature, hole)?, feature, 600);
    body = cad_kernel::boolean(&body, &hole, BoolOp::Difference)?;
    if modeled {
        body = internal_thread(feature, &body, r.d, r.pitch, 0.0, r.h)?;
    }
    let label = if spec.kind.is_imperial() { r.size.to_string() } else { format!("{}x{}", r.size, r.pitch) };
    let mark = ThreadMark { origin: DVec3::ZERO, dir: DVec3::Z, radius: rh, root_radius: r.d / 2.0, length: r.h, pitch: r.pitch, internal: true, label };
    Ok((body, vec![mark]))
}
