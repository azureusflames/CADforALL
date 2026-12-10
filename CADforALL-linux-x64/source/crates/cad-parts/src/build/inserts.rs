//! Threaded heat-set inserts for 3D-printed parts.

use super::shapes::{self, internal_thread, tap_drill, Profile};
use super::{unknown_size, ThreadMark};
use crate::catalog::PartSpec;
use crate::error::{invalid, PResult};
use crate::tables::misc::{InsertRow, INSERTS};
use cad_core::DVec3;
use cad_kernel::Solid;

pub fn row(spec: &PartSpec) -> PResult<InsertRow> {
    INSERTS.iter().copied().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map_or_else(|| unknown_size(spec), Ok)
}

/// Insert from z = 0 (top, flush with the face) down to z = −l: two knurl
/// bands (simplified as plain bands separated by a groove) and a tapered
/// lead-in at the bottom.
pub fn build(feature: u64, spec: &PartSpec, modeled: bool) -> PResult<(Solid, Vec<ThreadMark>)> {
    let r = row(spec)?;
    let l = spec.length;
    if l < 1.5 {
        return invalid("insert too short");
    }
    let ri = tap_drill(r.d, r.pitch) / 2.0;
    let ro = r.od / 2.0;
    let rg = (ro - 0.1 * (r.od - r.d)).max(ri + 0.2);
    let rl = (r.hole / 2.0 - 0.05).max(rg);
    let p = Profile::start(ri, 0.0)
        .line(ro, 0.0)
        .line(ro, -0.3 * l)
        .line(rg, -0.32 * l)
        .line(rg, -0.45 * l)
        .line(ro, -0.47 * l)
        .line(ro, -0.8 * l)
        .line(rl, -l)
        .line(ri, -l);
    let mut body = shapes::revolve(feature, p)?;
    if modeled {
        body = internal_thread(feature, &body, r.d, r.pitch, -l, 0.0)?;
    }
    let mark = ThreadMark {
        origin: DVec3::new(0.0, 0.0, 0.0),
        dir: DVec3::NEG_Z,
        radius: ri,
        root_radius: r.d / 2.0,
        length: l,
        pitch: r.pitch,
        internal: true,
        label: format!("{}x{}", r.size, r.pitch),
    };
    Ok((body, vec![mark]))
}
