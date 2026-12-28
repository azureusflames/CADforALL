//! Hole executor: resolve the size from the tables, place one revolved hole
//! tool per location (sketch point / face point), subtract them from the
//! target bodies, then thread tapped holes (modeled or cosmetic) and record
//! the callout data.

mod depth;
mod place;
mod record;
mod tap;

pub use depth::{first_exit, through_length};
pub use place::{candidate_bodies, face_frame, face_point_coords, planar_face, resolve_sites, sketch_point, HoleSite};
pub use record::HoleRecord;

use crate::feature::{BodyOp, HoleEnd, HoleFeature, HolePurpose, OpKind};
use crate::ids::BodyId;
use crate::regen::apply_op::apply;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::eval::Evaluator;
use crate::regen::state::RegenState;
use cad_core::Plane;
use cad_mech::build::place as place_solid;
use cad_mech::hole::{build_hole_tool, resolve, CalloutDepth, HoleBottom, HoleDims, HoleSpec, HoleTool};
use crate::expr::Expr;

fn opt_len(e: &Evaluator, x: &Expr) -> RResult<Option<f64>> {
    if x.as_str().trim().is_empty() { Ok(None) } else { e.length(x).map(Some) }
}

fn opt_angle(e: &Evaluator, x: &Expr) -> RResult<Option<f64>> {
    if x.as_str().trim().is_empty() { Ok(None) } else { e.angle(x).map(Some) }
}

/// The table lookup input of a hole feature (expressions evaluated).
pub fn hole_spec(e: &Evaluator, p: &HoleFeature) -> RResult<HoleSpec> {
    Ok(HoleSpec {
        hole_type: p.hole_type,
        purpose: p.purpose,
        standard: p.standard,
        size: p.size.clone(),
        fit: p.fit,
        head: p.head,
        diameter: opt_len(e, &p.diameter)?,
        cbore_diameter: opt_len(e, &p.cbore_diameter)?,
        cbore_depth: opt_len(e, &p.cbore_depth)?,
        csink_diameter: opt_len(e, &p.csink_diameter)?,
        csink_angle: opt_angle(e, &p.csink_angle)?,
        cdrill_diameter: opt_len(e, &p.cdrill_diameter)?,
        cdrill_depth: opt_len(e, &p.cdrill_depth)?,
        cdrill_angle: opt_angle(e, &p.cdrill_angle)?,
    })
}

/// Resolved diameters / depths of a hole feature (for dialogs and queries).
pub fn hole_dims(e: &Evaluator, p: &HoleFeature) -> RResult<HoleDims> {
    resolve(&hole_spec(e, p)?).map_err(|x| RegenError::Invalid(x.to_string()))
}

/// Body whose material the hole enters (first one containing a point just
/// below the shoulder).
fn body_at(state: &RegenState, bodies: &[BodyId], site: &HoleSite, along: &[f64]) -> Option<BodyId> {
    along.iter().find_map(|t| {
        let p = site.origin + site.dir * *t;
        bodies.iter().copied().find(|b| state.body(*b).is_some_and(|x| cad_kernel::point_inside(&x.solid.mesh, p)))
    })
}

pub fn run(ctx: &mut Ctx, p: &HoleFeature) -> RResult<()> {
    let e = ctx.eval;
    let dims = hole_dims(e, p)?;
    let sites = resolve_sites(ctx.state, e, p)?;
    let bodies = candidate_bodies(ctx.state, &p.targets);
    if bodies.is_empty() {
        return Err(RegenError::Invalid("there is no part to drill".into()));
    }
    let bottom = if p.flat_bottom { HoleBottom::Flat } else { HoleBottom::Point(e.angle(&p.tip_angle)?) };
    let blind = match p.end {
        HoleEnd::Blind => Some(e.length(&p.depth)?).filter(|d| *d > 0.0).ok_or_else(|| RegenError::Invalid("hole depth must be positive".into())).map(Some)?,
        _ => None,
    };
    let mut tools = Vec::with_capacity(sites.len());
    let mut runs = Vec::with_capacity(sites.len());
    let mut owners = Vec::with_capacity(sites.len());
    for (i, s) in sites.iter().enumerate() {
        let probe = HoleTool::new(&dims, 1.0, HoleBottom::Flat);
        let shoulder = probe.shoulder_depth();
        let exit = first_exit(ctx.state, &bodies, s.origin, s.dir);
        let (depth, bot) = match p.end {
            HoleEnd::Blind => (blind.unwrap_or_default(), bottom),
            HoleEnd::UpToNext => {
                let d = exit.ok_or_else(|| RegenError::Invalid(format!("hole {} does not enter the material", i + 1)))?;
                (d + probe.extend, HoleBottom::Flat)
            }
            HoleEnd::ThroughAll => {
                let d = through_length(ctx.state, &bodies, s.origin, s.dir);
                if d <= shoulder {
                    return Err(RegenError::Invalid(format!("hole {} points away from the part (try Flip)", i + 1)));
                }
                (d + 1.0 + 0.01 * d, HoleBottom::Flat)
            }
        };
        let tool = HoleTool::new(&dims, depth, bot);
        let local = build_hole_tool(ctx.feature.0, i, &tool).map_err(|x| RegenError::Invalid(format!("hole {}: {x}", i + 1)))?;
        tools.push(place_solid(&local, &Plane::from_normal(s.origin, s.dir).to_matrix()));
        let span = depth - shoulder;
        let samples: Vec<f64> = (1..8).map(|k| shoulder + span * k as f64 / 8.0).chain([0.5 * shoulder]).collect();
        let owner = body_at(ctx.state, &bodies, s, &samples);
        if owner.is_none() {
            return Err(RegenError::Invalid(format!("hole {} does not enter the material (try Flip)", i + 1)));
        }
        owners.push(owner);
        if dims.purpose == HolePurpose::Tapped {
            let pitch = dims.thread.as_ref().map_or(1.0, |t| t.pitch);
            let start = if dims.csink.is_some() { 0.0 } else { shoulder };
            let room = match p.end {
                HoleEnd::Blind => depth - start - 0.02 * pitch,
                HoleEnd::UpToNext => exit.unwrap_or(depth) - start,
                HoleEnd::ThroughAll => through_length(ctx.state, &bodies, s.origin, s.dir) - start,
            };
            if room <= 1e-6 {
                return Err(RegenError::Invalid(format!("hole {} is too shallow to tap", i + 1)));
            }
            let length = match opt_len(e, &p.tap_depth)? {
                Some(l) if l <= 0.0 => return Err(RegenError::Invalid("tap depth must be positive".into())),
                Some(l) if p.end == HoleEnd::Blind && l > room + 0.02 * pitch + 1e-9 => {
                    return Err(RegenError::Invalid(format!("tap depth {l:.2} exceeds the hole depth {:.2}", depth - start)));
                }
                Some(l) => l.min(room),
                None if p.end == HoleEnd::Blind => (room - 3.0 * pitch).max(0.5 * room),
                None => room,
            };
            let reaches_exit = p.end != HoleEnd::Blind && length >= room - 1e-9;
            runs.push(tap::TapRun { start, length, reaches_exit });
        }
    }
    // Up to next only cuts the bodies the holes start in (not a body
    // touching the exit face).
    let targets = if p.targets.is_empty() && p.end == HoleEnd::UpToNext {
        let mut t: Vec<BodyId> = owners.iter().flatten().copied().collect();
        t.sort();
        t.dedup();
        t
    } else {
        p.targets.clone()
    };
    let op = BodyOp { kind: OpKind::Remove, targets };
    apply(ctx.state, ctx.feature, &op, tools)?;
    let mut thread_tools = Vec::new();
    for (i, run) in runs.iter().enumerate() {
        match tap::tap(ctx.feature, i, &dims, &sites[i], run, p.thread_mode, owners[i])? {
            tap::TapOutput::Tool(t) => thread_tools.push(t),
            tap::TapOutput::Cosmetic(c) => ctx.state.cosmetic_threads.push(c),
        }
    }
    if !thread_tools.is_empty() {
        apply(ctx.state, ctx.feature, &op, thread_tools)?;
    }
    let tap_depth = if p.end == HoleEnd::Blind || !p.tap_depth.as_str().trim().is_empty() { runs.first().map(|r| r.length) } else { None };
    ctx.state.holes.push(HoleRecord {
        feature: ctx.feature,
        bodies: owners,
        sites,
        dims,
        depth: match p.end {
            HoleEnd::Blind => CalloutDepth::Blind(blind.unwrap_or_default()),
            _ => CalloutDepth::Through,
        },
        tap_depth,
    });
    Ok(())
}
