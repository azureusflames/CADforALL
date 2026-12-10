//! Combine a feature's tool solid(s) with existing bodies according to a BodyOp.

use super::error::{RResult, RegenError};
use super::state::{Body, RegenState};
use crate::feature::{BodyOp, OpKind};
use crate::ids::{BodyId, FeatureId};
use cad_kernel::Solid;
use cad_mesh::BoolOp;
use std::sync::Arc;

/// Bodies affected by `op`: explicit targets, or every body whose bbox overlaps the tool.
fn targets(state: &RegenState, op: &BodyOp, tool: &Solid) -> Vec<BodyId> {
    if !op.targets.is_empty() {
        return op.targets.iter().copied().filter(|t| state.body(*t).is_some()).collect();
    }
    let tb = tool.bbox();
    state.bodies.iter().filter(|b| b.solid.bbox().intersects(&tb)).map(|b| b.id).collect()
}

pub fn apply(state: &mut RegenState, feature: FeatureId, op: &BodyOp, tools: Vec<Solid>) -> RResult<()> {
    if tools.is_empty() {
        return Err(RegenError::Invalid("feature produced no geometry".into()));
    }
    match op.kind {
        OpKind::New => {
            // Union all tools of this feature into one new body.
            let mut it = tools.into_iter();
            let mut acc = it.next().unwrap();
            let mut extra = Vec::new();
            for t in it {
                if acc.bbox().intersects(&t.bbox()) {
                    acc = cad_kernel::boolean(&acc, &t, BoolOp::Union)?;
                } else {
                    extra.push(t);
                }
            }
            let mut sub = 0u64;
            for s in std::iter::once(acc).chain(extra) {
                let id = BodyId(feature.0 + (sub << 48));
                let name = state.next_body_name();
                state.bodies.push(Body { id, name, solid: Arc::new(s), last_feature: feature });
                sub += 1;
            }
            Ok(())
        }
        OpKind::Add => {
            for tool in tools {
                let tg = targets(state, op, &tool);
                if tg.is_empty() {
                    let name = state.next_body_name();
                    let id = BodyId(feature.0 + ((state.bodies.len() as u64) << 48));
                    state.bodies.push(Body { id, name, solid: Arc::new(tool), last_feature: feature });
                    continue;
                }
                // Merge tool and all targets into the first target.
                let mut acc = tool;
                for t in &tg {
                    let b = state.body(*t).unwrap();
                    acc = cad_kernel::boolean(&b.solid, &acc, BoolOp::Union)?;
                }
                let keep = tg[0];
                for t in &tg[1..] {
                    state.remove_body(*t);
                }
                let b = state.body_mut(keep).unwrap();
                b.solid = Arc::new(acc);
                b.last_feature = feature;
            }
            Ok(())
        }
        OpKind::Remove | OpKind::Intersect => {
            let bop = if op.kind == OpKind::Remove { BoolOp::Difference } else { BoolOp::Intersection };
            let mut any = false;
            for tool in &tools {
                for t in targets(state, op, tool) {
                    any = true;
                    let b = state.body(t).unwrap();
                    match cad_kernel::boolean(&b.solid, tool, bop) {
                        Ok(s) if !s.is_empty() => {
                            let b = state.body_mut(t).unwrap();
                            b.solid = Arc::new(s);
                            b.last_feature = feature;
                        }
                        Ok(_) => {
                            state.remove_body(t);
                        }
                        Err(e) => return Err(e.into()),
                    }
                }
            }
            if !any {
                return Err(RegenError::Invalid("tool does not touch any body".into()));
            }
            Ok(())
        }
    }
}
