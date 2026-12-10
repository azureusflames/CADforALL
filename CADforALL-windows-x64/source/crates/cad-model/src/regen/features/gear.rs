//! Gear executor: evaluate the parameters, build the gear with cad-mech in
//! its local frame and place it on the plane.

use crate::feature::{GearFeature, GearSize, SplineDef, SplineKind};
use crate::regen::apply_op::apply;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::eval::Evaluator;
use crate::regen::resolve::resolve_plane;
use crate::regen::state::RegenState;
use cad_core::{DMat4, DVec3, Plane};
use cad_mech::gear::{spline::find_spline, SplineBore, TipRelief};
use cad_mech::{Bore, GearSpec, Hub, Keyway};

fn mech(e: cad_mech::MechError) -> RegenError {
    match e {
        cad_mech::MechError::Invalid(m) => RegenError::Invalid(m),
        cad_mech::MechError::Kernel(m) => RegenError::Kernel(m),
    }
}

/// Count parameter that may be 0 (e.g. "same as this gear").
fn count0(e: &Evaluator, x: &crate::Expr) -> RResult<usize> {
    let v = e.number(x)?.round();
    if !(0.0..=10000.0).contains(&v) {
        return Err(RegenError::Invalid(format!("count must be between 0 and 10000 (got {v})")));
    }
    Ok(v as usize)
}

fn spline_bore(e: &Evaluator, s: &SplineDef) -> RResult<SplineBore> {
    if !s.size.trim().is_empty() {
        return find_spline(&s.size).ok_or_else(|| RegenError::Invalid(format!("unknown spline size '{}'", s.size)));
    }
    Ok(match s.kind {
        SplineKind::Straight => SplineBore::Straight { count: e.count(&s.count)?, minor: e.length(&s.minor)?, major: e.length(&s.major)?, width: e.length(&s.width)? },
        SplineKind::Involute => SplineBore::Involute { module: e.length(&s.module)?, teeth: e.count(&s.teeth)?, ref_diameter: e.length(&s.ref_diameter)? },
    })
}

/// Evaluate a gear feature into a plain [`GearSpec`] (also used by the UI
/// to show derived diameters live). Returns the spec and an optional
/// warning (e.g. bore too small for a standard key).
pub fn gear_spec(e: &Evaluator, p: &GearFeature) -> RResult<(GearSpec, Option<String>)> {
    let module = match &p.size {
        GearSize::Module(m) => e.length(m)?,
        GearSize::DiametralPitch(dp) => {
            let v = e.number(dp)?;
            if v <= 0.0 {
                return Err(RegenError::Invalid("diametral pitch must be positive".into()));
            }
            25.4 / v
        }
    };
    let bore_d = e.length(&p.bore)?.max(0.0);
    let mut warning = None;
    let keyway = if p.keyed && bore_d > 0.0 {
        match &p.key {
            Some(k) => Some(Keyway { width: e.length(&k.width)?, depth: e.length(&k.depth)? }),
            None => match cad_mech::gear::din6885(bore_d) {
                Some(k) => Some(Keyway { width: k.width, depth: k.hub_depth }),
                None => {
                    warning = Some(format!("no DIN 6885 key for a {bore_d:.2} mm bore: enter the key size"));
                    None
                }
            },
        }
    } else {
        None
    };
    let flat = match &p.flat {
        Some(f) if bore_d > 0.0 => Some(e.length(f)?),
        _ => None,
    };
    let hub = match &p.hub {
        Some(h) => Some(Hub { diameter: e.length(&h.diameter)?, length: e.length(&h.length)? }),
        None => None,
    };
    let spec = GearSpec {
        kind: p.gear_type,
        teeth: if p.gear_type == cad_mech::GearType::Worm { count0(e, &p.teeth)?.max(3) } else { e.count(&p.teeth)? },
        module,
        pressure_angle: e.angle(&p.pressure_angle)?,
        helix_angle: e.angle(&p.helix_angle)?,
        hand: p.hand,
        profile_shift: e.number(&p.profile_shift)?,
        addendum: e.number(&p.addendum)?,
        dedendum: e.number(&p.dedendum)?,
        root_fillet: e.number(&p.root_fillet)?,
        backlash: e.length(&p.backlash)?,
        face_width: e.length(&p.face_width)?,
        bore: Bore { diameter: bore_d, keyway, flat, spline: p.spline.as_ref().map(|sp| spline_bore(e, sp)).transpose()? },
        hub,
        rim_diameter: e.length(&p.rim_diameter)?,
        rack_height: e.length(&p.rack_height)?,
        mate_teeth: count0(e, &p.mate_teeth)?,
        starts: e.count(&p.starts)?,
        worm_diameter: e.length(&p.worm_diameter)?,
        tip_relief: None,
        spiral_angle: e.angle(&p.spiral_angle)?,
    };
    let mut spec = spec;
    if let Some(t) = &p.tip_relief {
        let od = cad_mech::GearDims::of(&spec).outside_diameter;
        let start = if t.start_diameter.as_str().trim().is_empty() { od - 1.2 * spec.module } else { e.length(&t.start_diameter)? };
        spec.tip_relief = Some(TipRelief { amount: e.length(&t.amount)?, start_diameter: start, parabolic: t.parabolic });
    }
    spec.validate().map_err(mech)?;
    Ok((spec, warning))
}

/// World placement of the gear's local frame.
pub fn gear_placement(e: &Evaluator, state: &RegenState, p: &GearFeature) -> RResult<DMat4> {
    let plane: Plane = resolve_plane(state, &p.plane)?;
    let (x, y) = (e.length(&p.position[0])?, e.length(&p.position[1])?);
    let off = e.length(&p.offset)?;
    let rot = e.angle(&p.rotation)?;
    Ok(plane.to_matrix() * DMat4::from_translation(DVec3::new(x, y, off)) * DMat4::from_rotation_z(rot))
}

pub fn run(ctx: &mut Ctx, p: &GearFeature) -> RResult<()> {
    let (spec, warning) = gear_spec(ctx.eval, p)?;
    if let Some(w) = warning {
        ctx.state.warnings.insert(ctx.feature, w);
    }
    let m = gear_placement(ctx.eval, ctx.state, p)?;
    let local = cad_mech::build::build_gear(ctx.feature.0, &spec).map_err(mech)?;
    let solid = cad_mech::build::place(&local, &m);
    apply(ctx.state, ctx.feature, &p.op, vec![solid])
}
