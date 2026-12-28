use super::edges::replace_body;
use crate::feature::{BooleanFeature, OpKind};
use crate::ids::BodyId;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use cad_mesh::BoolOp;

fn dedup_ids(ids: &[BodyId]) -> Vec<BodyId> {
    let mut out = Vec::with_capacity(ids.len());
    for &id in ids {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

pub fn run(ctx: &mut Ctx, p: &BooleanFeature) -> RResult<()> {
    let mut tools = dedup_ids(&p.tools);
    if tools.is_empty() {
        return Err(RegenError::Invalid("select tool bodies".into()));
    }
    let bop = match p.op {
        OpKind::New | OpKind::Add => BoolOp::Union,
        OpKind::Remove => BoolOp::Difference,
        OpKind::Intersect => BoolOp::Intersection,
    };
    let mut targets = dedup_ids(&p.targets);
    if targets.is_empty() {
        if bop == BoolOp::Union {
            targets.push(tools.remove(0));
            if tools.is_empty() {
                let t = targets[0];
                ctx.state.body(t).ok_or_else(|| RegenError::MissingRef(format!("body {t}")))?;
                return Ok(());
            }
        } else {
            return Err(RegenError::Invalid("select target bodies".into()));
        }
    }
    if targets.iter().any(|t| tools.contains(t)) {
        return Err(RegenError::Invalid("a body cannot be both target and tool".into()));
    }
    let tool_solids: Vec<_> = tools
        .iter()
        .map(|t| ctx.state.body(*t).map(|b| (*b.solid).clone()).ok_or_else(|| RegenError::MissingRef(format!("body {t}"))))
        .collect::<RResult<_>>()?;
    let combined_tools = if bop == BoolOp::Intersection && tool_solids.len() > 1 {
        let mut u = tool_solids[0].clone();
        for tool in &tool_solids[1..] {
            u = cad_kernel::boolean(&u, tool, BoolOp::Union)?;
        }
        vec![u]
    } else {
        tool_solids
    };
    for t in &targets {
        let mut acc = (*ctx.state.body(*t).ok_or_else(|| RegenError::MissingRef(format!("body {t}")))?.solid).clone();
        let mut empty = false;
        for tool in &combined_tools {
            match cad_kernel::boolean(&acc, tool, bop) {
                Ok(s) if !s.is_empty() => acc = s,
                Ok(_) | Err(cad_kernel::KernelError::EmptyResult) => {
                    empty = true;
                    break;
                }
                Err(e) => return Err(e.into()),
            }
        }
        if empty {
            ctx.state.remove_body(*t);
        } else {
            replace_body(ctx.state, *t, acc, ctx.feature);
        }
    }
    if !p.keep_tools {
        for t in &tools {
            ctx.state.remove_body(*t);
        }
    }
    Ok(())
}
