//! Combine a feature's tool solid(s) with existing bodies according to a BodyOp.

use super::error::{RResult, RegenError};
use super::state::{Body, RegenState};
use crate::feature::{BodyOp, OpKind};
use crate::ids::{BodyId, FeatureId};
use cad_kernel::Solid;
use cad_mesh::BoolOp;
use std::sync::Arc;

/// Deduplicated existing target bodies affected by `op` for `tool`.
fn targets(state: &RegenState, op: &BodyOp, tool: &Solid) -> Vec<BodyId> {
    if !op.targets.is_empty() {
        let mut out = Vec::new();
        for &t in &op.targets {
            if state.body(t).is_some() && !out.contains(&t) {
                out.push(t);
            }
        }
        return out;
    }
    let tb = tool.bbox();
    state.bodies.iter().filter(|b| b.solid.bbox().intersects(&tb)).map(|b| b.id).collect()
}

/// Next unique secondary sub-index (`sub << 48`) for bodies created by `feature`.
fn next_sub_for(state: &RegenState, feature: FeatureId) -> u64 {
    let mut next = 0u64;
    for b in &state.bodies {
        if (b.id.0 & 0x0000_FFFF_FFFF_FFFF) == feature.0 {
            let sub = b.id.0 >> 48;
            next = next.max(sub + 1);
        }
    }
    next
}

/// Union any transitively overlapping tool solids into connected tool components.
fn union_tools(mut tools: Vec<Solid>) -> RResult<Vec<Solid>> {
    loop {
        let mut merged_any = false;
        let mut i = 0;
        while i < tools.len() {
            let mut j = i + 1;
            while j < tools.len() {
                if tools[i].bbox().intersects(&tools[j].bbox()) {
                    let other = tools.remove(j);
                    tools[i] = cad_kernel::boolean(&tools[i], &other, BoolOp::Union)?;
                    merged_any = true;
                } else {
                    j += 1;
                }
            }
            i += 1;
        }
        if !merged_any {
            break;
        }
    }
    Ok(tools)
}

pub fn apply(state: &mut RegenState, feature: FeatureId, op: &BodyOp, tools: Vec<Solid>) -> RResult<()> {
    if tools.is_empty() {
        return Err(RegenError::Invalid("feature produced no geometry".into()));
    }
    match op.kind {
        OpKind::New => apply_new(state, feature, tools),
        OpKind::Add => apply_add(state, feature, op, tools),
        OpKind::Remove => apply_remove(state, feature, op, tools),
        OpKind::Intersect => apply_intersect(state, feature, op, tools),
    }
}

fn apply_new(state: &mut RegenState, feature: FeatureId, tools: Vec<Solid>) -> RResult<()> {
    let parts = union_tools(tools)?;
    let base_sub = next_sub_for(state, feature);
    for (idx, s) in parts.into_iter().enumerate() {
        let id = BodyId(feature.0 + ((base_sub + idx as u64) << 48));
        let name = state.next_body_name();
        state.bodies.push(Body { id, name, solid: Arc::new(s), last_feature: feature });
    }
    Ok(())
}

fn apply_add(state: &mut RegenState, feature: FeatureId, op: &BodyOp, tools: Vec<Solid>) -> RResult<()> {
    for tool in union_tools(tools)? {
        let tg = targets(state, op, &tool);
        if tg.is_empty() {
            let sub = next_sub_for(state, feature);
            let name = state.next_body_name();
            let id = BodyId(feature.0 + (sub << 48));
            state.bodies.push(Body { id, name, solid: Arc::new(tool), last_feature: feature });
            continue;
        }
        let mut acc = tool;
        for &t in &tg {
            let b = state.body(t).unwrap();
            acc = cad_kernel::boolean(&b.solid, &acc, BoolOp::Union)?;
        }
        let keep = tg[0];
        for &t in &tg[1..] {
            state.remove_body(t);
        }
        let b = state.body_mut(keep).unwrap();
        b.solid = Arc::new(acc);
        b.last_feature = feature;
    }
    Ok(())
}

fn apply_remove(state: &mut RegenState, feature: FeatureId, op: &BodyOp, tools: Vec<Solid>) -> RResult<()> {
    let mut any = false;
    for tool in &tools {
        for t in targets(state, op, tool) {
            any = true;
            let b = state.body(t).unwrap();
            match cad_kernel::boolean(&b.solid, tool, BoolOp::Difference) {
                Ok(s) if !s.is_empty() => {
                    let b = state.body_mut(t).unwrap();
                    b.solid = Arc::new(s);
                    b.last_feature = feature;
                }
                Ok(_) | Err(cad_kernel::KernelError::EmptyResult) => {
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

fn apply_intersect(state: &mut RegenState, feature: FeatureId, op: &BodyOp, tools: Vec<Solid>) -> RResult<()> {
    let tools = union_tools(tools)?;
    let mut all_targets: Vec<BodyId> = Vec::new();
    for tool in &tools {
        for t in targets(state, op, tool) {
            if !all_targets.contains(&t) {
                all_targets.push(t);
            }
        }
    }
    if all_targets.is_empty() {
        return Err(RegenError::Invalid("tool does not touch any body".into()));
    }
    for t in all_targets {
        let Some(orig) = state.body(t).map(|b| Arc::clone(&b.solid)) else { continue };
        let mut pieces: Vec<Solid> = Vec::new();
        for tool in &tools {
            if !orig.bbox().intersects(&tool.bbox()) {
                continue;
            }
            match cad_kernel::boolean(&orig, tool, BoolOp::Intersection) {
                Ok(part) if !part.is_empty() => pieces.push(part),
                Ok(_) | Err(cad_kernel::KernelError::EmptyResult) => {}
                Err(e) => return Err(e.into()),
            }
        }
        if pieces.is_empty() {
            state.remove_body(t);
        } else {
            let mut it = pieces.into_iter();
            let mut acc = it.next().unwrap();
            for p in it {
                acc = cad_kernel::boolean(&acc, &p, BoolOp::Union)?;
            }
            let b = state.body_mut(t).unwrap();
            b.solid = Arc::new(acc);
            b.last_feature = feature;
        }
    }
    Ok(())
}
