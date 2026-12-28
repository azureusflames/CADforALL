//! Closed loops and regions in 2D — the output of sketch region detection and
//! the input of extrude/revolve/sweep/loft.

use crate::curve2::Curve2;
use cad_core::{polygon_signed_area_2d, DVec2};
use serde::{Deserialize, Serialize};

/// One oriented curve segment of a loop, remembering which sketch entity it
/// came from (`source`) so that generated faces can be tagged persistently.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Segment2 {
    pub curve: Curve2,
    pub source: u64,
}

/// A closed chain of segments, head-to-tail. Outer loops are CCW, holes CW.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Loop2 {
    pub segments: Vec<Segment2>,
}

impl Loop2 {
    pub fn polyline(&self, tol: f64) -> Vec<DVec2> {
        let mut pts = Vec::new();
        for s in &self.segments {
            let p = s.curve.tessellate(tol);
            let skip = if pts.is_empty() { 0 } else { 1 };
            pts.extend(p.into_iter().skip(skip));
        }
        if pts.len() > 1 && (pts[0] - pts[pts.len() - 1]).length() < 1e-9 {
            pts.pop();
        }
        pts
    }
    /// Signed area (positive = CCW).
    pub fn signed_area(&self, tol: f64) -> f64 {
        polygon_signed_area_2d(&self.polyline(tol))
    }
    pub fn reverse(&mut self) {
        self.segments.reverse();
        for s in &mut self.segments {
            s.curve = s.curve.reversed();
        }
    }
}

/// A planar region: one CCW outer loop and any number of CW hole loops.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Region2 {
    pub outer: Loop2,
    pub holes: Vec<Loop2>,
}

impl Region2 {
    pub fn area(&self, tol: f64) -> f64 {
        self.outer.signed_area(tol).abs() - self.holes.iter().map(|h| h.signed_area(tol).abs()).sum::<f64>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_loop_reverse_flips_winding_and_roundtrips() {
        let mut lp = Loop2 { segments: vec![Segment2 { curve: Curve2::Circle { center: DVec2::ZERO, radius: 5.0 }, source: 1 }] };
        let a_ccw = lp.signed_area(1e-3);
        assert!(a_ccw > 78.0);
        lp.reverse();
        let a_cw = lp.signed_area(1e-3);
        assert!((a_cw + a_ccw).abs() < 1e-6);
        lp.reverse();
        assert!(matches!(lp.segments[0].curve, Curve2::Circle { .. }));
        assert!((lp.signed_area(1e-3) - a_ccw).abs() < 1e-6);
    }
}
