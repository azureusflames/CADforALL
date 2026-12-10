//! Sampling of sketch regions into polygons that remember which segment
//! (and so which face) every polygon edge belongs to.

use super::params::TessParams;
use crate::error::{KResult, KernelError};
use cad_core::DVec2;
use cad_geom::{Curve2, Loop2, Region2};
use std::collections::HashMap;

/// Identity of a profile segment: (sketch source id, occurrence index).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SegmentId {
    pub source: u64,
    pub sub: u32,
}

#[derive(Clone, Debug)]
pub struct SampledLoop {
    /// Polygon vertices (closed implicitly, no duplicate end point).
    pub points: Vec<DVec2>,
    /// For every polygon edge i -> i+1: index into `segments`.
    pub edge_segment: Vec<usize>,
    /// Segments of this loop in order (id and exact curve).
    pub segments: Vec<(SegmentId, Curve2)>,
}

#[derive(Clone, Debug)]
pub struct SampledRegion {
    /// Outer loop first (CCW), then holes (CW).
    pub loops: Vec<SampledLoop>,
}

impl SampledRegion {
    pub fn polygons(&self) -> Vec<Vec<DVec2>> {
        self.loops.iter().map(|l| l.points.clone()).collect()
    }
}

/// Sample a curve with chord / angle tolerance (both end points included).
pub fn sample_curve2(c: &Curve2, p: &TessParams) -> Vec<DVec2> {
    let n = match c {
        Curve2::Line { .. } => 1,
        Curve2::Arc { radius, start_angle, end_angle, ccw, .. } => {
            p.arc_segments(*radius, cad_geom::curve2::arc_sweep(*start_angle, *end_angle, *ccw))
        }
        Curve2::Circle { radius, .. } => p.arc_segments(*radius, std::f64::consts::TAU).max(3),
        Curve2::Ellipse { major, ratio, start_angle, end_angle, .. } => {
            let r = major.length() * ratio.min(1.0);
            p.arc_segments(r.max(1e-9), end_angle - start_angle).max(p.arc_segments(major.length(), end_angle - start_angle))
        }
        Curve2::BSpline { control, .. } => {
            if !crate::resolution::current().is_legacy() {
                return adaptive_curve2(c, p);
            }
            (control.len() * 8).clamp(8, 512)
        }
    };
    (0..=n).map(|i| c.point_at(i as f64 / n as f64)).collect()
}

/// Chord/angle-adaptive sampling by recursive bisection (B-splines at
/// non-legacy resolutions).
fn adaptive_curve2(c: &Curve2, p: &TessParams) -> Vec<DVec2> {
    let mut ts = vec![0.0];
    bisect(c, 0.0, 1.0, p, 0, &mut ts);
    ts.into_iter().map(|t| c.point_at(t)).collect()
}

fn bisect(c: &Curve2, t0: f64, t1: f64, p: &TessParams, depth: u32, out: &mut Vec<f64>) {
    let tm = 0.5 * (t0 + t1);
    let (a, m, b) = (c.point_at(t0), c.point_at(tm), c.point_at(t1));
    let (q1, q3) = (c.point_at(0.5 * (t0 + tm)), c.point_at(0.5 * (tm + t1)));
    let d = b - a;
    let dev = |x: DVec2| if d.length() > 1e-12 { cad_core::cross2(d, x - a).abs() / d.length() } else { (x - a).length() };
    let worst = dev(m).max(dev(q1)).max(dev(q3));
    let (u, v) = (m - a, b - m);
    let turn = if u.length() > 1e-12 && v.length() > 1e-12 { cad_core::cross2(u, v).atan2(u.dot(v)).abs() } else { 0.0 };
    if depth < 3 || (depth < 14 && (worst > p.chord_tol || turn > p.angle_tol)) {
        bisect(c, t0, tm, p, depth + 1, out);
        bisect(c, tm, t1, p, depth + 1, out);
    } else {
        out.push(t1);
    }
}

fn sample_loop(l: &Loop2, p: &TessParams, counters: &mut HashMap<u64, u32>, want_ccw: bool) -> KResult<SampledLoop> {
    let mut lp = l.clone();
    if (lp.signed_area(p.chord_tol) > 0.0) != want_ccw {
        lp.reverse();
        for s in &mut lp.segments {
            // A reversed full circle must become an explicit clockwise arc.
            if let Curve2::Circle { center, radius } = s.curve {
                s.curve = Curve2::Arc { center, radius, start_angle: 0.0, end_angle: 0.0, ccw: false };
            }
        }
    }
    let mut points = Vec::new();
    let mut edge_segment = Vec::new();
    let mut segments = Vec::new();
    for s in &lp.segments {
        let k = counters.entry(s.source).or_insert(0);
        let id = SegmentId { source: s.source, sub: *k };
        *k += 1;
        let si = segments.len();
        segments.push((id, s.curve.clone()));
        let pts = sample_curve2(&s.curve, p);
        for q in &pts[..pts.len() - 1] {
            points.push(*q);
            edge_segment.push(si);
        }
    }
    // Drop consecutive duplicates (zero-length polygon edges).
    let mut i = 0;
    while i < points.len() && points.len() > 2 {
        let j = (i + 1) % points.len();
        if (points[i] - points[j]).length() < 1e-9 {
            points.remove(j);
            edge_segment.remove(if j == 0 { 0 } else { i });
            if j == 0 {
                break;
            }
        } else {
            i += 1;
        }
    }
    if points.len() < 3 {
        return Err(KernelError::EmptyProfile);
    }
    Ok(SampledLoop { points, edge_segment, segments })
}

/// Sample a region (outer made CCW, holes CW). `counters` numbers repeated
/// uses of the same sketch source across all regions of a feature.
pub fn sample_region(r: &Region2, p: &TessParams, counters: &mut HashMap<u64, u32>) -> KResult<SampledRegion> {
    if r.outer.segments.is_empty() {
        return Err(KernelError::EmptyProfile);
    }
    let mut loops = vec![sample_loop(&r.outer, p, counters, true)?];
    for h in &r.holes {
        loops.push(sample_loop(h, p, counters, false)?);
    }
    Ok(SampledRegion { loops })
}
