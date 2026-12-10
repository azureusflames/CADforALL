//! Drag solving: move geometry toward a target while keeping constraints.
//!
//! The dragged parameters are moved to the target first and then given a small
//! step weight, so the minimum-norm correction prefers moving everything else.

use super::report::{DragTarget, SolveOptions, SolveReport};
use super::solve::solve_with;
use crate::model::{Geometry, ParamKey, Sketch};
use cad_core::DVec2;
use std::collections::HashSet;

/// Translate dragged entities and return the parameters to keep stiff.
pub(crate) fn apply_drags(sk: &mut Sketch, drags: &[DragTarget]) -> HashSet<ParamKey> {
    let mut stiff = HashSet::new();
    for d in drags {
        let Some(e) = sk.entities.get(&d.entity) else { continue };
        if e.external {
            continue;
        }
        let pts = match &e.geom {
            Geometry::Point { .. } => vec![d.entity],
            g => g.point_refs(),
        };
        let delta = d.to - d.from;
        for p in pts {
            if sk.entities.get(&p).is_some_and(|e| e.external) {
                continue;
            }
            if let Some(pos) = sk.point_pos(p) {
                sk.set_point_pos(p, pos + delta);
                stiff.insert(ParamKey { entity: p, slot: 0 });
                stiff.insert(ParamKey { entity: p, slot: 1 });
            }
        }
    }
    stiff
}

/// Drag a point to `target`.
pub fn drag_point(sk: &mut Sketch, point: u64, target: DVec2) -> SolveReport {
    let from = sk.point_pos(point).unwrap_or(target);
    solve_with(sk, &SolveOptions::default(), &[DragTarget { entity: point, from, to: target }])
}

/// Drag a whole entity by the cursor motion `from -> to`.
pub fn drag_entity(sk: &mut Sketch, entity: u64, from: DVec2, to: DVec2) -> SolveReport {
    solve_with(sk, &SolveOptions::default(), &[DragTarget { entity, from, to }])
}
