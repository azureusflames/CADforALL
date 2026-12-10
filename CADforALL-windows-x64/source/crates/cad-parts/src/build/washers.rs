//! Washers: ISO 7089 plain, DIN 127 B spring (split ring), SAE flat.

use super::shapes::{self, Profile};
use super::unknown_size;
use crate::catalog::{PartKind, PartSpec};
use crate::error::PResult;
use crate::tables::imperial::{IN, SAE_WASHERS};
use crate::tables::nuts_washers::{find_washer, WasherRow, DIN127B, ISO7089};
use cad_core::{DVec2, DVec3, Plane};
use cad_geom::{Curve2, Loop2, Region2, Segment2};
use cad_kernel::Solid;

pub fn row(spec: &PartSpec) -> PResult<WasherRow> {
    let r = match spec.kind {
        PartKind::FlatWasher => find_washer(&ISO7089, &spec.size),
        PartKind::SpringWasher => find_washer(&DIN127B, &spec.size),
        _ => SAE_WASHERS
            .iter()
            .find(|r| r.size.eq_ignore_ascii_case(spec.size.trim()))
            .map(|u| WasherRow { size: u.size, d1: u.id * IN, d2: u.od * IN, h: u.t * IN }),
    };
    r.map_or_else(|| unknown_size(spec), Ok)
}

pub fn build(feature: u64, spec: &PartSpec) -> PResult<Solid> {
    let r = row(spec)?;
    let (ri, ro) = (r.d1 / 2.0, r.d2 / 2.0);
    if spec.kind == PartKind::SpringWasher {
        return split_ring(feature, ri, ro, r.h);
    }
    let p = Profile::start(ri, 0.0).line(ro, 0.0).line(ro, r.h).line(ri, r.h);
    shapes::revolve(feature, p)
}

/// Flat split ring with a radial gap as wide as the section thickness
/// (DIN 127 B washers are twisted; modelled flat).
fn split_ring(feature: u64, ri: f64, ro: f64, s: f64) -> PResult<Solid> {
    let gap = s / ((ri + ro) / 2.0);
    let (a0, a1) = (gap / 2.0, std::f64::consts::TAU - gap / 2.0);
    let p = |r: f64, a: f64| DVec2::from_angle(a) * r;
    let segs = vec![
        Segment2 { curve: Curve2::Arc { center: DVec2::ZERO, radius: ro, start_angle: a0, end_angle: a1, ccw: true }, source: 1 },
        Segment2 { curve: Curve2::Line { a: p(ro, a1), b: p(ri, a1) }, source: 2 },
        Segment2 { curve: Curve2::Arc { center: DVec2::ZERO, radius: ri, start_angle: a1, end_angle: a0, ccw: false }, source: 3 },
        Segment2 { curve: Curve2::Line { a: p(ri, a0), b: p(ro, a0) }, source: 4 },
    ];
    let region = Region2 { outer: Loop2 { segments: segs }, holes: vec![] };
    let x = cad_kernel::extrude(feature, &Plane::XY, &[region], DVec3::Z, 0.0, s, 0.0)?;
    Ok(shapes::retag(&x, feature, 0))
}
