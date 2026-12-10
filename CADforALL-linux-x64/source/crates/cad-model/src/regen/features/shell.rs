use super::edges::replace_body;
use crate::feature::ShellFeature;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};

pub fn run(ctx: &mut Ctx, p: &ShellFeature) -> RResult<()> {
    let t = ctx.eval.length(&p.thickness)?;
    if t <= 0.0 {
        return Err(RegenError::Invalid("thickness must be positive".into()));
    }
    let body = p
        .faces
        .first()
        .map(|f| f.body)
        .or(p.body)
        .ok_or_else(|| RegenError::Invalid("select faces to remove or a body".into()))?;
    let tags: Vec<_> = p.faces.iter().filter(|f| f.body == body).map(|f| f.tag).collect();
    let s = ctx
        .state
        .body(body)
        .ok_or_else(|| RegenError::MissingRef(format!("body {body}")))?
        .solid
        .clone();
    let out = cad_kernel::shell(&s, ctx.feature.0, &tags, t, p.outward)?;
    replace_body(ctx.state, body, out, ctx.feature);
    Ok(())
}
