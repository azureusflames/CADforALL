//! Executor of [`SplitForPrintFeature`]: successive plane splits; dowel
//! positions are chosen on each uncut piece's section (cad-inspect), holes
//! are subtracted from both halves and pins added as new parts.

use crate::feature::SplitForPrintFeature;
use crate::ids::BodyId;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::state::Body;
use cad_core::{DMat4, DQuat, DVec3, FaceTag, Plane, Role};
use cad_kernel::ops::transform::copy_tag;
use cad_kernel::{BoolOp, Solid};
use std::sync::Arc;

struct Dowel {
    radius: f64,
    length: f64,
    clearance: f64,
    per_island: usize,
    pins: bool,
}

/// Cylinder of `radius` along `n`, centred on `p`, `len` long; faces get
/// unique copy tags (`instance`).
fn cylinder_at(feature: u64, p: DVec3, n: DVec3, radius: f64, len: f64, instance: u32) -> RResult<Solid> {
    let c = cad_kernel::primitives::cylinder(feature, radius, len)?;
    let m = DMat4::from_translation(p - n * (len * 0.5)) * DMat4::from_quat(DQuat::from_rotation_arc(DVec3::Z, n));
    Ok(c.transformed(&m).retagged(|t| copy_tag(t, instance)))
}

pub fn run(ctx: &mut Ctx, p: &SplitForPrintFeature) -> RResult<()> {
    if p.bodies.is_empty() {
        return Err(RegenError::Invalid("select parts to split".into()));
    }
    if p.cuts.is_empty() {
        return Err(RegenError::Invalid("add at least one cut plane".into()));
    }
    let dowel = match &p.dowels {
        Some(d) => Some(Dowel {
            radius: ctx.eval.length(&d.diameter)? * 0.5,
            length: ctx.eval.length(&d.length)?,
            clearance: ctx.eval.length(&d.clearance)?.max(0.0),
            per_island: d.per_island.clamp(1, 2) as usize,
            pins: d.pins,
        }),
        None => None,
    };
    if let Some(d) = &dowel
        && (d.radius <= 0.0 || d.length <= 0.0)
    {
        return Err(RegenError::Invalid("dowel diameter and length must be positive".into()));
    }
    let f = ctx.feature.0;
    let mut pieces: Vec<BodyId> = Vec::with_capacity(p.bodies.len());
    for &b in &p.bodies {
        if !pieces.contains(&b) {
            pieces.push(b);
        }
    }
    for b in &pieces {
        if ctx.state.body(*b).is_none() {
            return Err(RegenError::MissingRef(format!("body {b}")));
        }
    }
    let (mut next_piece, mut next_pin, mut instance) = (1u64, 0u64, 1u32);
    for (k, cut) in p.cuts.iter().enumerate() {
        let n = DVec3::from_array(cut.normal).normalize_or_zero();
        if n == DVec3::ZERO {
            return Err(RegenError::Invalid(format!("cut {}: zero normal", k + 1)));
        }
        let plane = Plane::from_normal(n * ctx.eval.length(&cut.offset)?, n);
        let mut after = Vec::new();
        for b in pieces {
            let src = ctx.state.body(b).expect("checked").solid.clone();
            let (front, back) = cad_kernel::split(&src, f, &plane)?;
            let retag = |s: Solid| s.retagged(|t| if t.feature == f && t.role == Role::Split && t.sub == 0 { FaceTag::new(f, Role::Split, t.index, k as u32 + 1) } else { t });
            let (mut front, mut back) = (front.map(retag), back.map(retag));
            if let (Some(d), true) = (&dowel, front.is_some() && back.is_some()) {
                let hole_r = d.radius + d.clearance;
                let spots = cad_inspect::print::dowel::dowel_positions(&src.mesh, &plane, hole_r, (hole_r * 0.8).max(1.2), d.per_island);
                for c in spots {
                    let hole = cylinder_at(f, c, n, hole_r, d.length + 2.0 * d.clearance, instance)?;
                    instance += 1;
                    for part in [&mut front, &mut back].into_iter().flatten() {
                        *part = cad_kernel::boolean(part, &hole, BoolOp::Difference)?;
                    }
                    if d.pins {
                        let pin = cylinder_at(f, c, n, d.radius, d.length, instance)?;
                        instance += 1;
                        next_pin += 1;
                        let id = BodyId(f + ((0x8000 + next_pin) << 48));
                        ctx.state.bodies.push(Body { id, name: format!("Dowel pin {next_pin}"), solid: Arc::new(pin), last_feature: ctx.feature });
                    }
                }
            }
            let old = ctx.state.remove_body(b).expect("checked");
            match (front, back) {
                (Some(fr), bk) => {
                    ctx.state.bodies.push(Body { id: old.id, name: old.name.clone(), solid: Arc::new(fr), last_feature: ctx.feature });
                    after.push(old.id);
                    if let Some(bk) = bk {
                        let id = BodyId(f + (next_piece << 48));
                        next_piece += 1;
                        let name = ctx.state.next_body_name();
                        ctx.state.bodies.push(Body { id, name, solid: Arc::new(bk), last_feature: ctx.feature });
                        after.push(id);
                    }
                }
                (None, Some(bk)) => {
                    ctx.state.bodies.push(Body { id: old.id, name: old.name.clone(), solid: Arc::new(bk), last_feature: ctx.feature });
                    after.push(old.id);
                }
                (None, None) => {}
            }
        }
        pieces = after;
    }
    Ok(())
}
