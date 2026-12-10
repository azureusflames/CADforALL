//! DIN 705 A set-screw shaft collar: chamfered ring (bottom face at z = 0,
//! toward +Z) with one radial tap-drill hole along +X at mid-width. The set
//! screw itself is a separate ISO 4026 part (see the info lines).

use super::shapes::{self, circle, extrude_on, tags, tap_drill, Profile};
use super::unknown_size;
use crate::catalog::PartSpec;
use crate::error::PResult;
use crate::tables::hardware::{CollarRow, DIN705};
use cad_core::Plane;
use cad_kernel::{BoolOp, Solid};

pub fn row(spec: &PartSpec) -> PResult<CollarRow> {
    DIN705.iter().copied().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map_or_else(|| unknown_size(spec), Ok)
}

pub fn build(feature: u64, spec: &PartSpec) -> PResult<Solid> {
    let r = row(spec)?;
    let (ri, ro, b) = (r.d / 2.0, r.od / 2.0, r.b);
    let c = 0.05 * r.od;
    let p = Profile::start(ri, 0.0).line(ro - c, 0.0).line(ro, c).line(ro, b - c).line(ro - c, b).line(ri, b);
    let ring = shapes::revolve(feature, p)?;
    // YZ plane: plane x = world Y, plane y = world Z, normal +X.
    let hole = extrude_on(feature, &Plane::YZ, &[circle(0.0, b / 2.0, tap_drill(r.screw.0, r.screw.1) / 2.0)], 0.5 * ri, ro + 1.0, tags::EXTRA)?;
    Ok(cad_kernel::boolean(&ring, &hole, BoolOp::Difference)?)
}
