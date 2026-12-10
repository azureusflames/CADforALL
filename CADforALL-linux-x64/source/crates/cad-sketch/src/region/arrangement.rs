//! Splitting curves at all mutual intersections, T-junctions and overlaps.

use crate::geom::bbox::{boxes_touch, curve_bbox};
use crate::geom::{closest_point, intersect_curves, sub_curve};
use cad_geom::Curve2;

/// A piece of a source curve between two arrangement vertices.
#[derive(Clone, Debug)]
pub(crate) struct Piece {
    pub source: u64,
    pub curve: Curve2,
}

/// Split every curve; closed curves are always split in (at least) two pieces.
pub(crate) fn split_all(curves: &[(u64, Curve2)], tol: f64) -> Vec<Piece> {
    let n = curves.len();
    let boxes: Vec<_> = curves.iter().map(|(_, c)| curve_bbox(c)).collect();
    let mut params: Vec<Vec<f64>> = vec![Vec::new(); n];
    for i in 0..n {
        if curves[i].1.is_closed() {
            params[i].push(0.5);
        }
        for j in (i + 1)..n {
            if !boxes_touch(&boxes[i], &boxes[j], tol) {
                continue;
            }
            for h in intersect_curves(&curves[i].1, &curves[j].1, tol) {
                params[i].push(h.ta);
                params[j].push(h.tb);
            }
        }
    }
    // end points of one curve lying on another (T-junctions, overlaps)
    for (j, (_, cj)) in curves.iter().enumerate() {
        if cj.is_closed() {
            continue;
        }
        for e in [cj.start(), cj.end()] {
            let pb = (e, e);
            for (i, (_, ci)) in curves.iter().enumerate() {
                if i != j && boxes_touch(&boxes[i], &pb, tol) {
                    let cp = closest_point(ci, e);
                    if cp.distance <= tol {
                        params[i].push(cp.t);
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    for (i, (src, c)) in curves.iter().enumerate() {
        let ts = clean_params(c, &mut params[i], tol);
        for w in ts.windows(2) {
            let piece = sub_curve(c, w[0], w[1]);
            if (piece.start() - piece.end()).length() <= tol && (piece.point_at(0.5) - piece.start()).length() <= tol {
                continue;
            }
            out.push(Piece { source: *src, curve: piece });
        }
    }
    out
}

/// Sorted split parameters including 0 and 1, without near-duplicates.
fn clean_params(c: &Curve2, ts: &mut [f64], tol: f64) -> Vec<f64> {
    ts.sort_by(|a, b| a.total_cmp(b));
    let end = c.point_at(1.0);
    let mut kept = vec![0.0];
    for &t in ts.iter() {
        if t <= 0.0 || t >= 1.0 {
            continue;
        }
        let p = c.point_at(t);
        let last = c.point_at(*kept.last().unwrap_or(&0.0));
        if (p - last).length() > tol && (p - end).length() > tol {
            kept.push(t);
        }
    }
    kept.push(1.0);
    kept
}
