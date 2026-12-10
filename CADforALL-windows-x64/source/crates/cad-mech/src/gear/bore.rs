//! Shaft hole loops: plain bore, keyway, D-flat.

use super::source;
use super::types::Bore;
use crate::error::{invalid, MResult};
use cad_core::DVec2;
use cad_geom::{Curve2, Loop2, Segment2};

fn line(a: DVec2, b: DVec2, source: u64) -> Segment2 {
    Segment2 { curve: Curve2::Line { a, b }, source }
}

/// The hole loop (CCW; the kernel orients it) or None for no hole.
/// The keyway points to +Y, the D-flat is on the −Y side.
pub fn bore_loop(b: &Bore) -> MResult<Option<Loop2>> {
    if let Some(s) = &b.spline {
        return super::spline::spline_loop(s, 1e-3).map(Some);
    }
    if b.diameter <= 0.0 {
        return Ok(None);
    }
    let r = b.diameter / 2.0;
    let arc = |a0: f64, a1: f64| Segment2 {
        curve: Curve2::Arc { center: DVec2::ZERO, radius: r, start_angle: a0, end_angle: a1, ccw: true },
        source: source::BORE,
    };
    let key = b.keyway.filter(|k| k.width > 0.0 && k.depth > 0.0);
    let flat = b.flat.filter(|f| *f > 0.0 && *f < r);
    if let Some(k) = key
        && k.width >= b.diameter * 0.95
    {
        return invalid("keyway wider than the bore");
    }
    if let Some(f) = flat
        && f < r * 0.3
    {
        return invalid("D-flat too deep (distance must be at least 30% of the radius)");
    }
    let mut segs = Vec::new();
    match (key, flat) {
        (None, None) => segs.push(Segment2 { curve: Curve2::Circle { center: DVec2::ZERO, radius: r }, source: source::BORE }),
        (Some(k), f) => {
            let hw = k.width / 2.0;
            let y0 = (r * r - hw * hw).sqrt();
            let top = r + k.depth;
            let (a_left, a_right) = (y0.atan2(-hw), y0.atan2(hw));
            match f {
                None => segs.push(arc(a_left, a_right + std::f64::consts::TAU)),
                Some(f) => {
                    let x = (r * r - f * f).sqrt();
                    let (b0, b1) = ((-f).atan2(-x), (-f).atan2(x));
                    segs.push(arc(a_left, b0 + std::f64::consts::TAU * f64::from(b0 < a_left)));
                    segs.push(line(DVec2::new(-x, -f), DVec2::new(x, -f), source::FLAT));
                    segs.push(arc(b1, a_right + std::f64::consts::TAU * f64::from(a_right < b1)));
                }
            }
            segs.push(line(DVec2::new(hw, y0), DVec2::new(hw, top), source::KEYWAY));
            segs.push(line(DVec2::new(hw, top), DVec2::new(-hw, top), source::KEYWAY));
            segs.push(line(DVec2::new(-hw, top), DVec2::new(-hw, y0), source::KEYWAY));
        }
        (None, Some(f)) => {
            let x = (r * r - f * f).sqrt();
            let (b0, b1) = ((-f).atan2(-x), (-f).atan2(x));
            segs.push(line(DVec2::new(-x, -f), DVec2::new(x, -f), source::FLAT));
            segs.push(arc(b1, b0 + std::f64::consts::TAU));
        }
    }
    super::outline::snap_loop(&mut segs);
    Ok(Some(Loop2 { segments: segs }))
}

/// Largest radius reached by the hole (for interference checks).
pub fn bore_extent(b: &Bore) -> f64 {
    if let Some(s) = &b.spline {
        return super::spline::spline_extent(s);
    }
    if b.diameter <= 0.0 {
        return 0.0;
    }
    let r = b.diameter / 2.0;
    match b.keyway {
        Some(k) if k.width > 0.0 && k.depth > 0.0 => ((r + k.depth).powi(2) + (k.width / 2.0).powi(2)).sqrt(),
        _ => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::types::Keyway;

    #[test]
    fn keyed_bore_area() {
        let b = Bore { diameter: 8.0, keyway: Some(Keyway { width: 2.0, depth: 1.0 }), flat: None, spline: None };
        let l = bore_loop(&b).unwrap().unwrap();
        let a = l.signed_area(1e-4);
        let circle = std::f64::consts::PI * 16.0;
        // Keyway rectangle above the chord at y = √15 minus the circular segment.
        let th = 2.0 * (0.25f64).asin();
        let extra = 2.0 * (5.0 - 15f64.sqrt()) - 16.0 / 2.0 * (th - th.sin());
        assert!((a - circle - extra).abs() < 0.01, "{a}");
        for w in l.segments.windows(2) {
            assert!((w[0].curve.end() - w[1].curve.start()).length() < 1e-9);
        }
    }

    #[test]
    fn d_flat_and_key() {
        let b = Bore { diameter: 10.0, keyway: Some(Keyway { width: 3.0, depth: 1.4 }), flat: Some(4.0), spline: None };
        let l = bore_loop(&b).unwrap().unwrap();
        assert!(l.signed_area(1e-4) > 0.0);
        let n = l.segments.len();
        assert!((l.segments[n - 1].curve.end() - l.segments[0].curve.start()).length() < 1e-9);
    }
}
