//! Model changes requested from the panel (each one undoable feature).

use cad_core::DVec3;
use cad_inspect::print::bed::SplitPlan;
use cad_kernel::Solid;
use cad_model::feature::DowelDef;
use cad_model::print_ops::{orient_features, split_feature};
use cad_model::{BodyId, ItemId, Session};
use std::sync::Arc;

/// Rotate `bodies` so `up` points to +Z, resting on z = 0.
pub fn orient_parts(session: &mut Session, studio: ItemId, bodies: &[(BodyId, Arc<Solid>)], up: DVec3) -> bool {
    let refs: Vec<(BodyId, &Solid)> = bodies.iter().map(|(b, s)| (*b, s.as_ref())).collect();
    let feats = orient_features(&refs, up);
    !feats.is_empty() && feats.into_iter().all(|(k, n)| session.add_feature(studio, k, Some(n)).is_some())
}

/// A Split-for-print feature with the planned cuts.
pub fn split_for_bed(session: &mut Session, studio: ItemId, bodies: Vec<BodyId>, plan: &SplitPlan, dowels: Option<DowelDef>) -> bool {
    session.add_feature(studio, split_feature(bodies, &plan.planes, dowels), None).is_some()
}
