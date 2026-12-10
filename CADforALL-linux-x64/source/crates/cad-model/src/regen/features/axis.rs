use crate::feature::{AxisDef, AxisFeature};
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::resolve::{resolve_axis, resolve_plane};
use cad_core::{Axis, DVec3};

pub fn run(ctx: &mut Ctx, p: &AxisFeature) -> RResult<()> {
    let mut axis = match &p.def {
        AxisDef::From(r) => resolve_axis(ctx.state, r)?,
        AxisDef::TwoPlanes { a, b } => {
            let pa = resolve_plane(ctx.state, a)?;
            let pb = resolve_plane(ctx.state, b)?;
            let dir = pa.normal.cross(pb.normal);
            if dir.length() < 1e-9 {
                return Err(RegenError::Invalid("planes are parallel".into()));
            }
            // Point on both planes: solve with the third equation dir·x = 0.
            let m = cad_core::DMat3::from_cols(pa.normal, pb.normal, dir).transpose();
            let rhs = DVec3::new(pa.normal.dot(pa.origin), pb.normal.dot(pb.origin), 0.0);
            Axis::new(m.inverse() * rhs, dir)
        }
        AxisDef::TwoPoints { a, b } => {
            let (a, b) = (DVec3::from_array(*a), DVec3::from_array(*b));
            if (b - a).length() < 1e-9 {
                return Err(RegenError::Invalid("points coincide".into()));
            }
            Axis::new(a, b - a)
        }
    };
    if p.flip {
        axis.dir = -axis.dir;
    }
    ctx.state.axes.insert(ctx.feature, axis);
    Ok(())
}
