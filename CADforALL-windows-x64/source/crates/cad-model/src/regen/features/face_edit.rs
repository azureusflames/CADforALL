//! Direct face edits: offset / move / delete (heal) / replace / draft.

use super::edges::replace_body;
use crate::feature::{FaceEditFeature, FaceEditOp};
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::resolve::{resolve_axis, resolve_plane};
use cad_core::{DMat4, DVec3, Plane};

pub fn run(ctx: &mut Ctx, p: &FaceEditFeature) -> RResult<()> {
    let body = p.faces.first().map(|f| f.body).ok_or_else(|| RegenError::Invalid("select faces".into()))?;
    if p.faces.iter().any(|f| f.body != body) {
        return Err(RegenError::Invalid("all faces must be on one body".into()));
    }
    let tags: Vec<_> = p.faces.iter().map(|f| f.tag).collect();
    let s = ctx.state.body(body).ok_or_else(|| RegenError::MissingRef(format!("body {body}")))?.solid.clone();
    let fid = ctx.feature.0;
    let out = match &p.op {
        FaceEditOp::Offset { distance } => cad_kernel::offset_faces(&s, fid, &tags, ctx.eval.length(distance)?)?,
        FaceEditOp::Move { translate, rotate } => {
            let t = DVec3::new(ctx.eval.length(&translate[0])?, ctx.eval.length(&translate[1])?, ctx.eval.length(&translate[2])?);
            let mut m = DMat4::from_translation(t);
            if let Some((ax, ang)) = rotate {
                let axis = resolve_axis(ctx.state, ax)?;
                m *= axis.rotation(ctx.eval.angle(ang)?);
            }
            cad_kernel::move_faces(&s, fid, &tags, m)?
        }
        FaceEditOp::Delete => cad_kernel::delete_faces(&s, fid, &tags)?,
        FaceEditOp::Replace { target, offset } => {
            let d = ctx.eval.length(offset)?;
            let tb = ctx.state.body(target.body).ok_or_else(|| RegenError::MissingRef(format!("body {}", target.body)))?;
            let tf = tb.solid.face(target.tag).ok_or_else(|| RegenError::MissingRef("replace target face".into()))?;
            let surf = tf
                .surface
                .offset(if tf.reversed { -d } else { d })
                .ok_or_else(|| RegenError::Invalid("target face has no exact surface".into()))?;
            cad_kernel::replace_with_surface(&s, fid, &tags, &surf)?
        }
        FaceEditOp::Draft { neutral, angle, flip } => {
            let pl = resolve_plane(ctx.state, neutral)?;
            let pl = if *flip { Plane::from_normal(pl.origin, -pl.normal) } else { pl };
            cad_kernel::draft_faces(&s, fid, &tags, &pl, ctx.eval.angle(angle)?)?
        }
    };
    replace_body(ctx.state, body, out, ctx.feature);
    Ok(())
}
