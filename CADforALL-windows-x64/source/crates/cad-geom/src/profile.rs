//! Closed loops and regions in 2D — the output of sketch region detection and
//! the input of extrude/revolve/sweep/loft.

use crate::curve2::Curve2;
use cad_core::{cross2, DVec2};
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
        let p = self.polyline(tol);
        let mut a = 0.0;
        for i in 0..p.len() {
            a += cross2(p[i], p[(i + 1) % p.len()]);
        }
        a * 0.5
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
