//! Spline (serration) bores: ISO 14 straight-sided and DIN 5480 involute
//! hub profiles, from tables or custom sizes.

use super::source;
use super::types::{GearSpec, GearType};
use crate::error::{invalid, MResult};
use cad_core::DVec2;
use cad_geom::{Curve2, Loop2, Segment2};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum SplineBore {
    /// ISO 14 straight-sided: `count` slots of `width` from the minor to the major diameter.
    Straight { count: usize, minor: f64, major: f64, width: f64 },
    /// DIN 5480 involute (30° pressure angle), reference diameter d_B.
    Involute { module: f64, teeth: usize, ref_diameter: f64 },
}

/// ISO 14 light (6×23×26 … 10×112×120) and medium series: (N, d, D, B).
const ISO14: [(usize, f64, f64, f64); 30] = [
    (6, 23.0, 26.0, 6.0), (6, 26.0, 30.0, 6.0), (6, 28.0, 32.0, 7.0), (8, 32.0, 36.0, 6.0), (8, 36.0, 40.0, 7.0),
    (8, 42.0, 46.0, 8.0), (8, 46.0, 50.0, 9.0), (8, 52.0, 58.0, 10.0), (8, 56.0, 62.0, 10.0), (8, 62.0, 68.0, 12.0),
    (10, 72.0, 78.0, 12.0), (10, 82.0, 88.0, 12.0), (10, 92.0, 98.0, 14.0), (10, 102.0, 108.0, 16.0), (10, 112.0, 120.0, 18.0),
    (6, 11.0, 14.0, 3.0), (6, 13.0, 16.0, 3.5), (6, 16.0, 20.0, 4.0), (6, 18.0, 22.0, 5.0), (6, 21.0, 25.0, 5.0),
    (6, 23.0, 28.0, 6.0), (6, 26.0, 32.0, 6.0), (6, 28.0, 34.0, 7.0), (8, 32.0, 38.0, 6.0), (8, 36.0, 42.0, 7.0),
    (8, 42.0, 48.0, 8.0), (8, 46.0, 54.0, 9.0), (8, 52.0, 60.0, 10.0), (8, 56.0, 65.0, 10.0), (8, 62.0, 72.0, 12.0),
];

/// DIN 5480 (d_B, m, z).
const DIN5480: [(f64, f64, usize); 20] = [
    (15.0, 0.8, 17), (17.0, 0.8, 20), (20.0, 0.8, 23), (20.0, 1.25, 14), (25.0, 1.25, 18), (30.0, 1.25, 22),
    (35.0, 1.25, 26), (40.0, 1.25, 30), (25.0, 2.0, 11), (30.0, 2.0, 14), (35.0, 2.0, 16), (40.0, 2.0, 18),
    (45.0, 2.0, 21), (50.0, 2.0, 24), (55.0, 2.0, 26), (60.0, 2.0, 28), (70.0, 3.0, 22), (80.0, 3.0, 25),
    (90.0, 3.0, 28), (100.0, 3.0, 32),
];

fn fmt(v: f64) -> String {
    if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v}") }
}

/// Named ISO 14 sizes ("6x23x26").
pub fn iso14_sizes() -> Vec<(String, SplineBore)> {
    ISO14
        .iter()
        .map(|&(n, d, dd, b)| (format!("{n}x{}x{}", fmt(d), fmt(dd)), SplineBore::Straight { count: n, minor: d, major: dd, width: b }))
        .collect()
}

/// Named DIN 5480 sizes ("W25x1.25x18").
pub fn din5480_sizes() -> Vec<(String, SplineBore)> {
    DIN5480
        .iter()
        .map(|&(db, m, z)| (format!("W{}x{}x{z}", fmt(db), fmt(m)), SplineBore::Involute { module: m, teeth: z, ref_diameter: db }))
        .collect()
}

/// Look a size up by designation in both tables (case/space-insensitive).
pub fn find_spline(name: &str) -> Option<SplineBore> {
    let norm = |s: &str| s.to_lowercase().replace(' ', "").replace('×', "x");
    let want = norm(name);
    iso14_sizes().into_iter().chain(din5480_sizes()).find(|(n, _)| norm(n) == want).map(|(_, s)| s)
}

/// Largest radius reached by the hub profile.
pub fn spline_extent(s: &SplineBore) -> f64 {
    match *s {
        SplineBore::Straight { major, width, .. } => ((major / 2.0).powi(2) + (width / 2.0).powi(2)).sqrt(),
        SplineBore::Involute { module, ref_diameter, .. } => ref_diameter / 2.0 + 0.1 * module,
    }
}

fn polar(r: f64, a: f64) -> DVec2 {
    DVec2::new(r * a.cos(), r * a.sin())
}

/// The hub (hole) loop, CCW.
pub fn spline_loop(s: &SplineBore, tol: f64) -> MResult<Loop2> {
    match *s {
        SplineBore::Straight { count, minor, major, width } => straight(count, minor, major, width),
        SplineBore::Involute { module, teeth, ref_diameter } => involute(module, teeth, ref_diameter, tol),
    }
}

fn straight(n: usize, d: f64, dd: f64, b: f64) -> MResult<Loop2> {
    let (r, rr, hb) = (d / 2.0, dd / 2.0, b / 2.0);
    if n < 3 || hb >= r * (std::f64::consts::PI / n as f64).sin() || rr <= r {
        return invalid("spline slots do not fit: check count, diameters and width");
    }
    let (am, a_maj) = ((hb / r).asin(), (hb / rr).asin());
    let pitch = TAU / n as f64;
    let mut segs = Vec::new();
    for k in 0..n {
        let c = pitch * k as f64;
        let rot = |p: DVec2| polar(p.length(), p.y.atan2(p.x) + c);
        let (xm, xmaj) = ((r * r - hb * hb).sqrt(), (rr * rr - hb * hb).sqrt());
        let line = |a: DVec2, b: DVec2| Segment2 { curve: Curve2::Line { a: rot(a), b: rot(b) }, source: source::SPLINE };
        segs.push(line(DVec2::new(xm, -hb), DVec2::new(xmaj, -hb)));
        segs.push(Segment2 { curve: Curve2::Arc { center: DVec2::ZERO, radius: rr, start_angle: c - a_maj, end_angle: c + a_maj, ccw: true }, source: source::SPLINE });
        segs.push(line(DVec2::new(xmaj, hb), DVec2::new(xm, hb)));
        segs.push(Segment2 { curve: Curve2::Arc { center: DVec2::ZERO, radius: r, start_angle: c + am, end_angle: c + pitch - am, ccw: true }, source: source::BORE });
    }
    super::outline::snap_loop(&mut segs);
    Ok(Loop2 { segments: segs })
}

/// DIN 5480 hub: internal involute teeth, 30°, profile shift from d_B,
/// tip (minor) Ø d_B − 1.8 m, root Ø d_B + 0.2 m (approximation of the
/// standard's tolerance-free basic profile).
fn involute(m: f64, z: usize, db: f64, tol: f64) -> MResult<Loop2> {
    if m <= 0.0 || z < 6 {
        return invalid("involute spline needs a positive module and at least 6 teeth");
    }
    let d = m * z as f64;
    let x = (db - d - 1.1 * m) / (2.0 * m);
    let spec = GearSpec {
        kind: GearType::Internal,
        teeth: z,
        module: m,
        pressure_angle: 30f64.to_radians(),
        // The hub's spaces match the shaft's teeth (shaft shift +x).
        profile_shift: -x,
        addendum: (d - db + 1.8 * m) / (2.0 * m) + x,
        dedendum: (db + 0.2 * m - d) / (2.0 * m) - x,
        root_fillet: 0.16,
        ..GearSpec::default()
    };
    let dims = super::GearDims::of(&spec);
    let mut l = super::internal::internal_loop(&spec, &dims, tol)?;
    for s in &mut l.segments {
        s.source = source::SPLINE + (s.source << 8);
    }
    Ok(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_and_loops() {
        assert_eq!(iso14_sizes().len(), 30);
        let s = find_spline("6 x 23 x 26").unwrap();
        let l = spline_loop(&s, 1e-3).unwrap();
        let a = l.signed_area(1e-3);
        // Circle of Ø23 plus 6 slots of 6 × 1.5 (roughly).
        let base = std::f64::consts::PI * 11.5 * 11.5;
        assert!(a > base + 6.0 * 6.0 * 1.2 && a < base + 6.0 * 6.0 * 2.0, "{a}");
        let w = find_spline("W25x1.25x18").unwrap();
        let l = spline_loop(&w, 1e-3).unwrap();
        let pts = l.polyline(1e-3);
        let rmin = pts.iter().map(|p| p.length()).fold(f64::INFINITY, f64::min);
        let rmax = pts.iter().map(|p| p.length()).fold(0.0, f64::max);
        assert!((rmin - (25.0 - 1.8 * 1.25) / 2.0).abs() < 0.02, "{rmin}");
        assert!((rmax - (25.0 + 0.2 * 1.25) / 2.0).abs() < 0.02, "{rmax}");
        assert!(l.signed_area(1e-3) > 0.0);
    }
}
