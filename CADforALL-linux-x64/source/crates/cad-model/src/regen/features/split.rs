use crate::feature::SplitFeature;
use crate::ids::BodyId;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::resolve::resolve_plane;
use crate::regen::state::Body;
use std::sync::Arc;

pub fn run(ctx: &mut Ctx, p: &SplitFeature) -> RResult<()> {
    let plane = resolve_plane(ctx.state, &p.plane)?;
    if p.bodies.is_empty() {
        return Err(RegenError::Invalid("select bodies to split".into()));
    }
    let mut bodies = Vec::with_capacity(p.bodies.len());
    for &b in &p.bodies {
        if !bodies.contains(&b) {
            bodies.push(b);
        }
    }
    for (i, b) in bodies.iter().enumerate() {
        let src = ctx.state.body(*b).ok_or_else(|| RegenError::MissingRef(format!("body {b}")))?.solid.clone();
        let (front, back) = cad_kernel::split(&src, ctx.feature.0, &plane)?;
        let old = ctx.state.remove_body(*b).unwrap();
        if let Some(f) = front {
            ctx.state.bodies.push(Body { id: old.id, name: old.name.clone(), solid: Arc::new(f), last_feature: ctx.feature });
        }
        if p.keep_both
            && let Some(k) = back
        {
            let id = BodyId(ctx.feature.0 + ((i as u64 + 1) << 48));
            let name = ctx.state.next_body_name();
            ctx.state.bodies.push(Body { id, name, solid: Arc::new(k), last_feature: ctx.feature });
        }
    }
    Ok(())
}
