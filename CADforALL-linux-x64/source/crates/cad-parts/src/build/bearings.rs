//! Deep groove ball bearings: simplified shielded ring (default) or inner
//! ring + outer ring with raceway grooves + balls (`detailed`).

use super::shapes::{self, tags, Profile};
use super::{concat, unknown_size};
use crate::catalog::PartSpec;
use crate::error::PResult;
use crate::tables::misc::{BearingRow, BEARINGS};
use cad_core::{DMat4, DVec3};
use cad_kernel::Solid;
use std::f64::consts::PI;

pub fn row(spec: &PartSpec) -> PResult<BearingRow> {
    BEARINGS.iter().copied().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map_or_else(|| unknown_size(spec), Ok)
}

/// Ball radius and count used by the detailed model (ball Ø ≈ 0.28 (D − d),
/// which matches common 6xx / 60xx bearings within ~10 %).
pub fn balls(r: &BearingRow) -> (f64, usize) {
    let w = (r.od - r.d) / 2.0;
    let rb = 0.28 * w;
    let rm = (r.d + r.od) / 4.0;
    let n = ((0.6 * PI * rm / rb).floor() as usize).clamp(5, 40);
    (rb, n)
}

pub fn build(feature: u64, spec: &PartSpec) -> PResult<Solid> {
    let r = row(spec)?;
    if spec.detailed { detailed(feature, &r) } else { simplified(feature, &r) }
}

fn edge_chamfer(r: &BearingRow) -> f64 {
    (0.08 * (r.od - r.d) / 2.0).min(0.1 * r.b).min(0.5)
}

/// One solid: inner + outer ring joined by recessed shields (2Z look).
fn simplified(feature: u64, r: &BearingRow) -> PResult<Solid> {
    let (a, b) = (r.d / 2.0, r.od / 2.0);
    let w = b - a;
    let (ri, ro) = (a + 0.32 * w, b - 0.32 * w);
    let e = (0.06 * r.b).min(0.3);
    let c = edge_chamfer(r);
    let h = r.b;
    let p = Profile::start(a + c, 0.0)
        .line(ri, 0.0)
        .line(ri, e)
        .line(ro, e)
        .line(ro, 0.0)
        .line(b - c, 0.0)
        .line(b, c)
        .line(b, h - c)
        .line(b - c, h)
        .line(ro, h)
        .line(ro, h - e)
        .line(ri, h - e)
        .line(ri, h)
        .line(a + c, h)
        .line(a, h - c)
        .line(a, c);
    shapes::revolve(feature, p)
}

fn detailed(feature: u64, r: &BearingRow) -> PResult<Solid> {
    let (a, b, h) = (r.d / 2.0, r.od / 2.0, r.b);
    let (rb, n) = balls(r);
    let rm = (a + b) / 2.0;
    let rg = 1.04 * rb; // raceway groove radius (ball clearance 4 %)
    let (ri, ro) = (rm - 0.75 * rb, rm + 0.75 * rb);
    let hz = (rg * rg - (rm - ri).powi(2)).sqrt();
    let c = edge_chamfer(r);
    let zc = h / 2.0;
    let inner = Profile::start(a + c, 0.0)
        .line(ri, 0.0)
        .line(ri, zc - hz)
        .arc(ri, zc + hz, (rm, zc), false)
        .line(ri, h)
        .line(a + c, h)
        .line(a, h - c)
        .line(a, c);
    let outer = Profile::start(b - c, 0.0)
        .line(b, c)
        .line(b, h - c)
        .line(b - c, h)
        .line(ro, h)
        .line(ro, zc + hz)
        .arc(ro, zc - hz, (rm, zc), false)
        .line(ro, 0.0);
    let mut parts = vec![shapes::revolve(feature, inner)?, shapes::retag(&shapes::revolve(feature, outer)?, feature, 100)];
    let ball = cad_kernel::primitives::sphere(feature, rb)?;
    for i in 0..n {
        let a = i as f64 * 2.0 * PI / n as f64;
        let m = DMat4::from_translation(DVec3::new(rm * a.cos(), rm * a.sin(), zc));
        let s = cad_mech::build::place(&ball, &m);
        parts.push(shapes::retag(&s, feature, tags::BALL + 2 * i as u64));
    }
    concat(&parts)
}
