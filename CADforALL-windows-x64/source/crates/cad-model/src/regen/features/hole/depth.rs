//! Hole depth along the axis: first exit from the material (up to next)
//! and the extent of the bodies (through all).

use crate::ids::BodyId;
use crate::regen::state::RegenState;
use cad_core::DVec3;
use cad_mesh::{query::ray_pick_all, Bvh};

/// Distance from `origin` along `dir` to where the axis first leaves the
/// material of `bodies` (None when it never enters a body).
pub fn first_exit(state: &RegenState, bodies: &[BodyId], origin: DVec3, dir: DVec3) -> Option<f64> {
    let mut best: Option<f64> = None;
    for b in bodies.iter().filter_map(|b| state.body(*b)) {
        let m = &b.solid.mesh;
        let probe = (b.solid.bbox().diagonal() * 1e-6).max(1e-6);
        let start = origin + dir * probe;
        let hits = ray_pick_all(m, &Bvh::from_mesh(m), start, dir);
        if let Some(h) = hits.iter().find(|h| h.normal.dot(dir) > 1e-9) {
            let d = h.distance + probe;
            best = Some(best.map_or(d, |x: f64| x.min(d)));
        }
    }
    best
}

/// Largest distance along `dir` from `origin` to any corner of the bodies'
/// bounding boxes (0 when every body lies behind the start).
pub fn through_length(state: &RegenState, bodies: &[BodyId], origin: DVec3, dir: DVec3) -> f64 {
    let mut far: f64 = 0.0;
    for b in bodies.iter().filter_map(|b| state.body(*b)) {
        let bb = b.solid.bbox();
        for i in 0..8 {
            let c = DVec3::new(
                if i & 1 == 0 { bb.min.x } else { bb.max.x },
                if i & 2 == 0 { bb.min.y } else { bb.max.y },
                if i & 4 == 0 { bb.min.z } else { bb.max.z },
            );
            far = far.max((c - origin).dot(dir));
        }
    }
    far
}
