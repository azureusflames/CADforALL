//! Standard part executor: build the part with cad-parts in its insertion
//! frame, place it (plane or hole axis) and combine it by the body op.

use crate::feature::{StandardPartFeature, ThreadDisplay};
use crate::regen::apply_op::apply;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::eval::Evaluator;
use crate::regen::features::thread::thread_face;
use crate::regen::resolve::resolve_plane;
use crate::regen::state::{CosmeticThread, RegenState};
use crate::ids::BodyId;
use cad_core::{DMat4, DVec3, Plane};
use cad_parts::PartSpec;

fn parts(e: cad_parts::PartError) -> RegenError {
    match e {
        cad_parts::PartError::Invalid(m) => RegenError::Invalid(m),
        cad_parts::PartError::Kernel(m) => RegenError::Kernel(m),
    }
}

/// Evaluate the feature into a plain [`PartSpec`].
pub fn part_spec(e: &Evaluator, p: &StandardPartFeature) -> RResult<PartSpec> {
    let mut spec = PartSpec::new(p.part);
    spec.size = if p.size.trim().is_empty() { p.part.default_size().to_string() } else { p.size.trim().to_string() };
    if !p.part.sizes().iter().any(|s| s.eq_ignore_ascii_case(&spec.size)) {
        return Err(RegenError::Invalid(format!("unknown size '{}' for {} (sizes: {})", spec.size, p.part.label(), p.part.sizes().join(", "))));
    }
    spec.length = if !p.part.has_length() {
        0.0
    } else if p.length.as_str().trim().is_empty() {
        p.part.default_length(&spec.size).unwrap_or(10.0)
    } else {
        e.length(&p.length)?
    };
    spec.thread = p.thread;
    spec.detailed = p.detailed;
    Ok(spec)
}

/// World matrix of the part's insertion frame.
pub fn part_placement(e: &Evaluator, state: &RegenState, p: &StandardPartFeature) -> RResult<DMat4> {
    let (x, y) = (e.length(&p.position[0])?, e.length(&p.position[1])?);
    let off = e.length(&p.offset)?;
    let rot = e.angle(&p.rotation)?;
    let (base, flip_in_place) = match &p.hole {
        Some(h) => {
            let tf = thread_face(state, h)?;
            // Open end: blind holes → the free end (flip reverses orientation
            // at that open end); through holes → the end along the axis
            // direction (flip picks the opposite end).
            let single_free = matches!(tf.free, [true, false] | [false, true]);
            let use_hi = match tf.free {
                [true, false] => false,
                [false, true] => true,
                _ => !p.flip,
            };
            let (t, z) = if use_hi { (tf.extent[1], tf.dir) } else { (tf.extent[0], -tf.dir) };
            // For a hole the part's +Z points out of the material (away from
            // the hole bottom); for a shaft the same rule gives the free end.
            (Plane::from_normal(tf.origin + tf.dir * t, z).to_matrix(), single_free && p.flip)
        }
        None => (resolve_plane(state, &p.plane)?.to_matrix(), p.flip),
    };
    let flip = if flip_in_place { DMat4::from_rotation_x(std::f64::consts::PI) } else { DMat4::IDENTITY };
    Ok(base * DMat4::from_translation(DVec3::new(x, y, off)) * DMat4::from_rotation_z(rot) * flip)
}

pub fn run(ctx: &mut Ctx, p: &StandardPartFeature) -> RResult<()> {
    let spec = part_spec(ctx.eval, p)?;
    let m = part_placement(ctx.eval, ctx.state, p)?;
    let built = cad_parts::build_part(ctx.feature.0, &spec).map_err(parts)?;
    let solid = cad_mech::build::place(&built.solid, &m);
    apply(ctx.state, ctx.feature, &p.op, vec![solid])?;
    if spec.thread == ThreadDisplay::Cosmetic {
        // Annotate the body the part ended up in (new body = feature id).
        let body = ctx.state.bodies.iter().rev().find(|b| b.last_feature == ctx.feature).map(|b| b.id).unwrap_or(BodyId(ctx.feature.0));
        for t in built.threads {
            ctx.state.cosmetic_threads.push(CosmeticThread {
                feature: ctx.feature,
                body,
                origin: m.transform_point3(t.origin),
                dir: m.transform_vector3(t.dir).normalize(),
                radius: t.radius,
                root_radius: t.root_radius,
                length: t.length,
                pitch: t.pitch,
                internal: t.internal,
                label: format!("{} - {:.2} mm", t.label, t.length),
            });
        }
    }
    Ok(())
}
