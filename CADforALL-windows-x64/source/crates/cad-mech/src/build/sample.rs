//! Adaptive sampling of profile loops into polygons that remember which
//! segment every polygon edge belongs to (like the kernel's sampler, but
//! B-splines are subdivided by chord/angle tolerance instead of a fixed
//! 8 points per control point, which keeps gear meshes small).

use crate::error::{invalid, MResult};
use cad_core::DVec2;
use cad_geom::{Curve2, Loop2, Region2};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct Tol {
    pub chord: f64,
    pub angle: f64,
}

/// One sampled loop: polygon (no repeated end point), segment index of
/// every edge i → i+1, and the segments' (source, sub, curve).
#[derive(Clone, Debug)]
pub struct Sampled {
    pub points: Vec<DVec2>,
    pub edge_segment: Vec<usize>,
    pub segments: Vec<(u64, u32, Curve2)>,
}

/// Sample a region: outer loop CCW, holes CW.
pub fn sample(r: &Region2, tol: Tol) -> MResult<Vec<Sampled>> {
    let mut counters = HashMap::new();
    let mut out = vec![sample_loop(&r.outer, tol, true, &mut counters)?];
    for h in &r.holes {
        out.push(sample_loop(h, tol, false, &mut counters)?);
    }
    Ok(out)
}

fn sample_loop(l: &Loop2, tol: Tol, ccw: bool, counters: &mut HashMap<u64, u32>) -> MResult<Sampled> {
    let mut lp = l.clone();
    if (lp.signed_area(tol.chord) > 0.0) != ccw {
        lp.reverse();
        for s in &mut lp.segments {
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
        let si = segments.len();
        segments.push((s.source, *k, s.curve.clone()));
        *k += 1;
        let pts = curve_points(&s.curve, tol);
        for q in &pts[..pts.len() - 1] {
            if points.last().is_some_and(|p: &DVec2| (*p - *q).length() < 1e-9) {
                continue;
            }
            points.push(*q);
            edge_segment.push(si);
        }
    }
    while points.len() > 3 && (points[0] - points[points.len() - 1]).length() < 1e-9 {
        points.pop();
        edge_segment.pop();
    }
    if points.len() < 3 {
        return invalid("profile loop has fewer than 3 points");
    }
    Ok(Sampled { points, edge_segment, segments })
}

/// Points along a curve (both ends included).
pub fn curve_points(c: &Curve2, tol: Tol) -> Vec<DVec2> {
    match c {
        Curve2::Line { a, b } => vec![*a, *b],
        Curve2::Arc { radius, start_angle, end_angle, ccw, .. } => {
            let sweep = cad_geom::curve2::arc_sweep(*start_angle, *end_angle, *ccw);
            uniform(c, cad_geom::sampling::segments_for_arc(*radius, sweep, tol.chord, tol.angle))
        }
        Curve2::Circle { radius, .. } => uniform(c, cad_geom::sampling::segments_for_arc(*radius, std::f64::consts::TAU, tol.chord, tol.angle).max(3)),
        _ => {
            let mut ts = vec![0.0];
            subdivide(c, 0.0, 1.0, tol, 0, &mut ts);
            ts.iter().map(|t| c.point_at(*t)).collect()
        }
    }
}

fn uniform(c: &Curve2, n: usize) -> Vec<DVec2> {
    (0..=n).map(|i| c.point_at(i as f64 / n as f64)).collect()
}

fn subdivide(c: &Curve2, t0: f64, t1: f64, tol: Tol, depth: u32, out: &mut Vec<f64>) {
    let (a, b) = (c.point_at(t0), c.point_at(t1));
    let tm = 0.5 * (t0 + t1);
    let (q1, m, q3) = (c.point_at(0.5 * (t0 + tm)), c.point_at(tm), c.point_at(0.5 * (tm + t1)));
    let dev = [q1, m, q3].iter().map(|p| seg_dist(*p, a, b)).fold(0.0, f64::max);
    let turn = (m - a).angle_to(b - m).abs();
    if depth < 2 || (depth < 12 && (dev > tol.chord || turn > tol.angle)) {
        subdivide(c, t0, tm, tol, depth + 1, out);
        subdivide(c, tm, t1, tol, depth + 1, out);
    } else {
        out.push(t1);
    }
}

fn seg_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-300)).clamp(0.0, 1.0);
    (a + ab * t - p).length()
}
