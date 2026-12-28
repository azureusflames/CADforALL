//! Primitive solids, built in local coordinates (base on the XY plane,
//! Z up) and tagged `Role::Primitive` with a fixed face number:
//!
//! * box: 0 front (-Y), 1 right (+X), 2 back (+Y), 3 left (-X), 4 bottom, 5 top
//! * cylinder: 0 side, 1 bottom, 2 top
//! * cone: 0 side, 1 bottom, 2 top
//! * sphere: 0;  torus: 0

use super::{extrude::extrude, revolve::revolve};
use crate::error::{invalid, KResult};
use crate::solid::Solid;
use cad_core::{Axis, DVec2, DVec3, FaceTag, Plane, Role};
use cad_geom::{Curve2, Loop2, Region2, Segment2};
use std::f64::consts::{FRAC_PI_2, TAU};

fn seg(curve: Curve2, source: u64) -> Segment2 {
    Segment2 { curve, source }
}
fn line(a: (f64, f64), b: (f64, f64), source: u64) -> Segment2 {
    seg(Curve2::Line { a: DVec2::new(a.0, a.1), b: DVec2::new(b.0, b.1) }, source)
}
fn region(segments: Vec<Segment2>) -> Region2 {
    Region2 { outer: Loop2 { segments }, holes: vec![] }
}

/// Map builder tags to primitive face numbers: Side{source} -> source,
/// StartCap -> `caps.0`, EndCap -> `caps.1`.
fn retag(s: Solid, feature: u64, caps: (u64, u64)) -> Solid {
    s.retagged(|t| {
        let index = match t.role {
            Role::StartCap => caps.0,
            Role::EndCap => caps.1,
            _ => t.index,
        };
        FaceTag::new(feature, Role::Primitive, index, 0)
    })
}

fn positive(v: &[f64]) -> bool {
    v.iter().all(|x| x.is_finite() && *x > 0.0)
}

/// Box `x` by `y` by `z`, centred on the origin in XY, from z = 0 up.
pub fn box_solid(feature: u64, x: f64, y: f64, z: f64) -> KResult<Solid> {
    if !positive(&[x, y, z]) {
        return invalid("box dimensions must be positive");
    }
    let (hx, hy) = (x / 2.0, y / 2.0);
    let r = region(vec![
        line((-hx, -hy), (hx, -hy), 0),
        line((hx, -hy), (hx, hy), 1),
        line((hx, hy), (-hx, hy), 2),
        line((-hx, hy), (-hx, -hy), 3),
    ]);
    Ok(retag(extrude(feature, &Plane::XY, &[r], DVec3::Z, 0.0, z, 0.0)?, feature, (4, 5)))
}

/// Cylinder of `radius` along +Z from z = 0 to `height`.
pub fn cylinder(feature: u64, radius: f64, height: f64) -> KResult<Solid> {
    if !positive(&[radius, height]) {
        return invalid("cylinder dimensions must be positive");
    }
    let r = region(vec![seg(Curve2::Circle { center: DVec2::ZERO, radius }, 0)]);
    Ok(retag(extrude(feature, &Plane::XY, &[r], DVec3::Z, 0.0, height, 0.0)?, feature, (1, 2)))
}

/// Cone / frustum with bottom radius `r1` (z = 0) and top radius `r2`
/// (z = height). One radius may be zero.
pub fn cone(feature: u64, r1: f64, r2: f64, height: f64) -> KResult<Solid> {
    if !(r1.is_finite() && r2.is_finite() && height.is_finite() && height > 0.0 && r1 >= 0.0 && r2 >= 0.0 && r1.max(r2) > 0.0) {
        return invalid("cone dimensions must be positive");
    }
    let mut segs = Vec::new();
    if r1 > 0.0 {
        segs.push(line((0.0, 0.0), (r1, 0.0), 1));
    }
    segs.push(line((r1, 0.0), (r2, height), 0));
    if r2 > 0.0 {
        segs.push(line((r2, height), (0.0, height), 2));
    }
    segs.push(line((0.0, height), (0.0, 0.0), 3));
    let s = revolve(feature, &Plane::XZ, &[region(segs)], &Axis::Z, 0.0, TAU)?;
    Ok(retag(s, feature, (1, 2)))
}

/// Sphere of `radius` centred on the origin.
pub fn sphere(feature: u64, radius: f64) -> KResult<Solid> {
    if !positive(&[radius]) {
        return invalid("sphere radius must be positive");
    }
    let r = region(vec![
        seg(Curve2::Arc { center: DVec2::ZERO, radius, start_angle: -FRAC_PI_2, end_angle: FRAC_PI_2, ccw: true }, 0),
        line((0.0, radius), (0.0, -radius), 1),
    ]);
    Ok(retag(revolve(feature, &Plane::XZ, &[r], &Axis::Z, 0.0, TAU)?, feature, (1, 2)))
}

/// Torus about Z centred on the origin (`minor < major`).
pub fn torus(feature: u64, major: f64, minor: f64) -> KResult<Solid> {
    if !positive(&[major, minor]) || minor >= major {
        return invalid("torus needs 0 < minor < major");
    }
    let r = region(vec![seg(Curve2::Circle { center: DVec2::new(major, 0.0), radius: minor }, 0)]);
    Ok(retag(revolve(feature, &Plane::XZ, &[r], &Axis::Z, 0.0, TAU)?, feature, (1, 2)))
}
