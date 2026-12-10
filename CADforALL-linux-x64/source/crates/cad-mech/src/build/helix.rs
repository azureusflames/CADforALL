//! Transverse sections of screw-symmetric solids (worms, threads).
//!
//! A helicoidal solid whose axial profile is r = f(x) (period P, lead
//! L = starts · P) has, in the plane z = 0, the section r(θ) = f(−L θ / 2π)
//! (right hand). Rotating that section by 2π z / L while extruding along z
//! reproduces the helicoid exactly at every station, so worms and threads
//! reuse the twisted [`super::stack`] builder.

use crate::fit::fit_curve;
use cad_core::DVec2;
use cad_geom::{Curve2, Loop2, Segment2};
use std::f64::consts::TAU;

/// Piecewise-linear periodic axial profile: `(x, r)` break points over one
/// period, first and last with the same radius, x ascending.
#[derive(Clone, Debug, PartialEq)]
pub struct AxialProfile {
    pub period: f64,
    pub points: Vec<(f64, f64)>,
}

impl AxialProfile {
    /// Radius at axial position x.
    pub fn radius_at(&self, x: f64) -> f64 {
        let x0 = self.points[0].0;
        let u = x0 + (x - x0).rem_euclid(self.period);
        for w in self.points.windows(2) {
            if u >= w[0].0 && u <= w[1].0 {
                let d = w[1].0 - w[0].0;
                return if d.abs() < 1e-15 { w[1].1 } else { w[0].1 + (w[1].1 - w[0].1) * (u - w[0].0) / d };
            }
        }
        self.points[0].1
    }
    pub fn max_radius(&self) -> f64 {
        self.points.iter().map(|p| p.1).fold(0.0, f64::max)
    }
    pub fn min_radius(&self) -> f64 {
        self.points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min)
    }
}

fn polar(r: f64, t: f64) -> DVec2 {
    DVec2::new(r * t.cos(), r * t.sin())
}

/// Transverse section loop for `starts` thread starts, hand sign `hand`
/// (+1 right, −1 left). Faces: source = (start + 1) << 4 | piece.
pub fn helix_section(p: &AxialProfile, starts: usize, hand: f64, tol: f64) -> Loop2 {
    let n = starts.max(1);
    let lead = p.period * n as f64;
    let theta = |x: f64| -hand * TAU * x / lead;
    let mut segs: Vec<Segment2> = Vec::new();
    for s in 0..n {
        let off = s as f64 * p.period;
        for (k, w) in p.points.windows(2).enumerate() {
            let ((xa, ra), (xb, rb)) = (w[0], w[1]);
            let (xa, xb) = (xa + off, xb + off);
            let src = ((s as u64 + 1) << 4) | (k as u64 & 15);
            let (ta, tb) = (theta(xa), theta(xb));
            let curve = if (xb - xa).abs() < 1e-12 {
                if (rb - ra).abs() < 1e-12 {
                    continue;
                }
                Curve2::Line { a: polar(ra, ta), b: polar(rb, ta) }
            } else if (rb - ra).abs() < 1e-12 {
                Curve2::Arc { center: DVec2::ZERO, radius: ra, start_angle: ta, end_angle: tb, ccw: tb > ta }
            } else {
                let pts: Vec<DVec2> = (0..=32)
                    .map(|i| {
                        let u = i as f64 / 32.0;
                        polar(ra + (rb - ra) * u, ta + (tb - ta) * u)
                    })
                    .collect();
                fit_curve(&pts, tol)
            };
            segs.push(Segment2 { curve, source: src });
        }
    }
    merge_arcs(&mut segs);
    crate::gear::outline::snap_loop(&mut segs);
    Loop2 { segments: segs }
}

/// Merge consecutive origin-centred arcs of equal radius and direction
/// (root flats split by the period boundary).
fn merge_arcs(segs: &mut Vec<Segment2>) {
    let same = |a: &Curve2, b: &Curve2| match (a, b) {
        (Curve2::Arc { radius: r1, ccw: c1, .. }, Curve2::Arc { radius: r2, ccw: c2, .. }) => (r1 - r2).abs() < 1e-12 && c1 == c2,
        _ => false,
    };
    let mut i = 0;
    while segs.len() > 2 && i < segs.len() {
        let j = (i + 1) % segs.len();
        if same(&segs[i].curve, &segs[j].curve) {
            let end = match segs[j].curve {
                Curve2::Arc { end_angle, .. } => end_angle,
                _ => unreachable!(),
            };
            if let Curve2::Arc { end_angle, .. } = &mut segs[i].curve {
                *end_angle = end;
            }
            segs.remove(j);
            if j < i {
                i -= 1;
            }
        } else {
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(p: f64) -> AxialProfile {
        AxialProfile { period: p, points: vec![(0.0, 4.0), (0.25 * p, 4.0), (0.25 * p, 5.0), (0.75 * p, 5.0), (0.75 * p, 4.0), (p, 4.0)] }
    }

    #[test]
    fn section_closes_and_has_expected_area() {
        for starts in [1, 2, 3] {
            let l = helix_section(&square(2.0), starts, 1.0, 1e-4);
            let n = l.segments.len();
            for i in 0..n {
                let gap = (l.segments[i].curve.end() - l.segments[(i + 1) % n].curve.start()).length();
                assert!(gap < 1e-9, "gap {gap} at {i}");
            }
            // Half the angle at r=4, half at r=5.
            let want = std::f64::consts::PI * (16.0 + 25.0) / 2.0;
            assert!((l.signed_area(1e-4).abs() - want).abs() < 0.01 * want);
        }
        assert!((square(2.0).radius_at(1.0) - 5.0).abs() < 1e-12);
        assert!((square(2.0).radius_at(2.2) - 4.0).abs() < 1e-12);
    }
}
