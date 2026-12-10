//! Boundary of a planar face as a sketch region (for "extrude a face").

use crate::solid::Solid;
use cad_core::{FaceTag, Plane};
use cad_geom::convert::curve3_to_2d;
use cad_geom::{Curve2, Loop2, Region2, Segment2};

/// The face's boundary loops expressed in `plane`'s 2D coordinates; the
/// outer loop is CCW, holes CW. Segment sources are the edge tag hashes.
/// Returns None if the face does not exist or is not planar.
pub fn planar_face_region(s: &Solid, face: FaceTag, plane: &Plane) -> Option<Region2> {
    let f = s.face(face)?;
    if !matches!(f.surface, cad_geom::Surface::Plane(_)) || f.loops.is_empty() {
        return None;
    }
    let tol = s.bbox().diagonal().max(1.0) * 1e-4;
    let mut loops: Vec<(f64, Loop2)> = Vec::new();
    for l in &f.loops {
        let mut segs = Vec::new();
        for oe in l {
            let e = &s.edges[oe.edge];
            let curve = if oe.forward { e.curve.clone() } else { e.curve.reversed() };
            let source = e.tag.hash64();
            match curve {
                cad_geom::Curve3::Polyline(pts) => {
                    // Each polyline piece becomes a line segment.
                    for w in pts.windows(2) {
                        let (a, b) = (plane.to_local(w[0]), plane.to_local(w[1]));
                        segs.push(Segment2 { curve: Curve2::Line { a, b }, source });
                    }
                }
                c => segs.push(Segment2 { curve: curve3_to_2d(plane, &c, tol), source }),
            }
        }
        let lp = Loop2 { segments: segs };
        loops.push((lp.signed_area(tol), lp));
    }
    loops.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    let mut it = loops.into_iter();
    let (a0, mut outer) = it.next()?;
    if a0 < 0.0 {
        outer.reverse();
    }
    let holes = it
        .map(|(a, mut l)| {
            if a > 0.0 {
                l.reverse();
            }
            l
        })
        .collect();
    Some(Region2 { outer, holes })
}
