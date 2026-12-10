use super::edges::replace_body;
use crate::feature::{BooleanFeature, OpKind};
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use cad_mesh::BoolOp;

pub fn run(ctx: &mut Ctx, p: &BooleanFeature) -> RResult<()> {
    if p.tools.is_empty() {
        return Err(RegenError::Invalid("select tool bodies".into()));
    }
    let bop = match p.op {
        OpKind::New | OpKind::Add => BoolOp::Union,
        OpKind::Remove => BoolOp::Difference,
        OpKind::Intersect => BoolOp::Intersection,
    };
    let mut targets = p.targets.clone();
    let mut tools = p.tools.clone();
    if bop == BoolOp::Union && targets.is_empty() {
        targets.push(tools.remove(0));
    }
    let tool_solids: Vec<_> = tools
        .iter()
        .map(|t| ctx.state.body(*t).map(|b| b.solid.clone()).ok_or_else(|| RegenError::MissingRef(format!("body {t}"))))
        .collect::<RResult<_>>()?;
    for t in &targets {
        let mut acc = (*ctx.state.body(*t).ok_or_else(|| RegenError::MissingRef(format!("body {t}")))?.solid).clone();
        for tool in &tool_solids {
            acc = cad_kernel::boolean(&acc, tool, bop)?;
        }
        replace_body(ctx.state, *t, acc, ctx.feature);
    }
    if !p.keep_tools {
        for t in &tools {
            ctx.state.remove_body(*t);
        }
    }
    Ok(())
}
