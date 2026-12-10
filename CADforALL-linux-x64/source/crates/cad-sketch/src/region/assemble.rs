//! Conversion of a face cycle into a [`Loop2`], merging consecutive pieces of
//! the same source curve back together.

use super::faces::{oriented, Cycle};
use super::graph::Graph;
use cad_core::cross2;
use cad_geom::curve2::arc_sweep;
use cad_geom::{Curve2, Loop2, Segment2};
use std::f64::consts::TAU;

/// Loop signature element: (source id, traversed in source direction).
pub(crate) type SigItem = (u64, bool);

/// Build the loop and its signature.
pub(crate) fn build_loop(g: &Graph, cycle: &Cycle, tol: f64) -> (Loop2, Vec<SigItem>) {
    let mut segs: Vec<(Segment2, bool)> = cycle
        .hes
        .iter()
        .map(|h| (Segment2 { curve: oriented(g, *h), source: g.edges[h.edge].source }, h.forward))
        .collect();
    merge_all(&mut segs, tol);
    if segs.len() == 1
        && let Curve2::Arc { center, radius, start_angle, end_angle, ccw: true } = segs[0].0.curve
        && (arc_sweep(start_angle, end_angle, true) - TAU).abs() < 1e-9
    {
        segs[0].0.curve = Curve2::Circle { center, radius };
    }
    let sig = segs.iter().map(|(s, f)| (s.source, *f)).collect();
    (Loop2 { segments: segs.into_iter().map(|(s, _)| s).collect() }, sig)
}

fn merge_all(segs: &mut Vec<(Segment2, bool)>, tol: f64) {
    let mut changed = true;
    while changed && segs.len() > 1 {
        changed = false;
        let n = segs.len();
        for i in 0..n {
            let j = (i + 1) % n;
            if segs[i].0.source != segs[j].0.source || segs[i].1 != segs[j].1 {
                continue;
            }
            if let Some(m) = merge(&segs[i].0.curve, &segs[j].0.curve, tol) {
                segs[i].0.curve = m;
                segs.remove(j);
                if j == 0 {
                    // the merged segment was the last one; keep it in front to preserve order
                    let last = segs.pop();
                    if let Some(l) = last {
                        segs.insert(0, l);
                    }
                }
                changed = true;
                break;
            }
        }
    }
}

/// Merge `b` (starting where `a` ends) into `a` when both lie on the same carrier curve.
fn merge(a: &Curve2, b: &Curve2, tol: f64) -> Option<Curve2> {
    match (a, b) {
        (Curve2::Line { a: a0, b: a1 }, Curve2::Line { a: _, b: b1 }) => {
            let (d1, d2) = (*a1 - *a0, *b1 - *a1);
            (cross2(d1, d2).abs() <= tol * (d1.length() + d2.length()) && d1.dot(d2) > 0.0)
                .then_some(Curve2::Line { a: *a0, b: *b1 })
        }
        (
            Curve2::Arc { center: c1, radius: r1, start_angle: s1, end_angle: e1, ccw: w1 },
            Curve2::Arc { center: c2, radius: r2, start_angle: s2, end_angle: e2, ccw: w2 },
        ) if (*c1 - *c2).length() <= tol && (r1 - r2).abs() <= tol && w1 == w2 => {
            let sw = arc_sweep(*s1, *e1, *w1) + arc_sweep(*s2, *e2, *w2);
            (sw.abs() <= TAU + 1e-9).then_some(Curve2::Arc { center: *c1, radius: *r1, start_angle: *s1, end_angle: s1 + sw, ccw: *w1 })
        }
        (
            Curve2::Ellipse { center: c1, major: m1, ratio: q1, start_angle: s1, end_angle: e1 },
            Curve2::Ellipse { center: c2, major: m2, ratio: q2, start_angle: s2, end_angle: e2 },
        ) if (*c1 - *c2).length() <= tol && (*m1 - *m2).length() <= tol && (q1 - q2).abs() < 1e-12 => {
            let total = (e1 - s1) + (e2 - s2);
            (total.abs() <= TAU + 1e-9).then_some(Curve2::Ellipse {
                center: *c1,
                major: *m1,
                ratio: *q1,
                start_angle: *s1,
                end_angle: s1 + total,
            })
        }
        _ => None,
    }
}
