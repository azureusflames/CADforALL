//! Thread executor: find the cylinder's axis and extent, resolve the size,
//! then cut a helical groove (modeled) or record an annotation (cosmetic).

use crate::feature::{ThreadFeature, ThreadLength, ThreadMode, ThreadProfile, ThreadStandard};
use crate::feature::{BodyOp, OpKind};
use crate::refs::FaceRef;
use crate::regen::apply_op::apply;
use crate::regen::context::Ctx;
use crate::regen::error::{RResult, RegenError};
use crate::regen::eval::Evaluator;
use crate::regen::state::{CosmeticThread, RegenState};
use cad_core::{DVec3, Plane};
use cad_kernel::FaceKind;
use cad_mech::build::{build_thread_tool, ThreadTool};
use cad_mech::thread::{closest_size, find_size, ThreadForm, ThreadGeometry};

/// The selected cylinder: axis, radius, extent along the axis, orientation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadFace {
    pub origin: DVec3,
    pub dir: DVec3,
    pub radius: f64,
    /// Axial extent [t0, t1] of the face measured from `origin` along `dir`.
    pub extent: [f64; 2],
    /// Hole (face normal toward the axis).
    pub hole: bool,
    /// Ends where the material does not continue (threads may run out).
    pub free: [bool; 2],
}

/// Analyse a cylindrical face for threading.
pub fn thread_face(state: &RegenState, f: &FaceRef) -> RResult<ThreadFace> {
    let body = state.body(f.body).ok_or_else(|| RegenError::MissingRef(format!("body {}", f.body)))?;
    let solid = &body.solid;
    let info = cad_kernel::face_info(solid, f.tag).ok_or_else(|| RegenError::MissingRef("face no longer exists".into()))?;
    let FaceKind::Cylinder { axis, radius } = info.kind else {
        return Err(RegenError::Invalid("select a cylindrical face (shaft or hole) to thread".into()));
    };
    let face = solid.face(f.tag).unwrap();
    let dir = axis.dir.normalize();
    let pts = cad_kernel::face_sample_points(solid, f.tag);
    let (mut t0, mut t1) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in &pts {
        let t = (*p - axis.origin).dot(dir);
        t0 = t0.min(t);
        t1 = t1.max(t);
    }
    if !t0.is_finite() || !t1.is_finite() || t1 <= t0 {
        return Err(RegenError::Invalid("cylindrical face has no length".into()));
    }
    // Probe just beyond each end, half a millimetre (or 5% of r) off the wall.
    let probe = (0.05 * radius).clamp(0.05, 0.5);
    let e1 = cad_core::any_perpendicular(dir).normalize();
    let r_in = if face.reversed { radius + probe } else { radius - probe };
    let free = [t0 - probe, t1 + probe].map(|t| {
        let p = axis.origin + dir * t + e1 * r_in;
        !cad_kernel::point_inside(&solid.mesh, p)
    });
    Ok(ThreadFace { origin: axis.origin, dir, radius, extent: [t0, t1], hole: face.reversed, free })
}

/// Resolved thread: designation, pitch and groove geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedThread {
    pub name: String,
    pub major: f64,
    pub geometry: ThreadGeometry,
    pub internal: bool,
}

/// Resolve size / pitch / profile for a face of radius `radius`.
pub fn resolve_thread(e: &Evaluator, p: &ThreadFeature, radius: f64, internal: bool) -> RResult<ResolvedThread> {
    let pitch_override = if p.pitch.as_str().trim().is_empty() { None } else { Some(e.length(&p.pitch)?) };
    let (name, major, pitch) = if p.standard == ThreadStandard::Custom {
        let pitch = pitch_override.ok_or_else(|| RegenError::Invalid("custom thread: enter the pitch".into()))?;
        let major = if internal { 2.0 * radius + 1.0825 * pitch } else { 2.0 * radius };
        (format!("Ø{:.3}x{pitch}", major), major, pitch)
    } else {
        let size = if p.size.trim().is_empty() {
            closest_size(p.standard, 2.0 * radius, internal)
        } else {
            find_size(p.standard, &p.size)
        }
        .ok_or_else(|| RegenError::Invalid(format!("unknown {} size '{}'", p.standard.label(), p.size)))?;
        let pitch = pitch_override.unwrap_or(size.pitch);
        (size.name, size.major, pitch)
    };
    let form = match p.profile {
        ThreadProfile::Iso60 => ThreadForm::Iso60,
        ThreadProfile::Trapezoidal => ThreadForm::Trapezoidal,
        ThreadProfile::Acme => ThreadForm::Acme,
        ThreadProfile::Square => ThreadForm::Square,
        ThreadProfile::Custom => {
            let depth = if p.depth.as_str().trim().is_empty() { 0.6 * pitch } else { e.length(&p.depth)? };
            ThreadForm::Custom { angle: e.angle(&p.angle)?, depth }
        }
    };
    let geometry = ThreadGeometry::new(form, pitch, internal).map_err(|e| RegenError::Invalid(e.to_string()))?;
    Ok(ResolvedThread { name, major, geometry, internal })
}

pub fn run(ctx: &mut Ctx, p: &ThreadFeature) -> RResult<()> {
    let face = p.face.ok_or_else(|| RegenError::Invalid("select a cylindrical face".into()))?;
    let tf = thread_face(ctx.state, &face)?;
    let internal = p.internal.unwrap_or(tf.hole);
    let rt = resolve_thread(ctx.eval, p, tf.radius, internal)?;
    let nominal_face = if internal { rt.major - 1.0825 * rt.geometry.pitch } else { rt.major };
    if p.standard != ThreadStandard::Custom && (2.0 * tf.radius - nominal_face).abs() > 0.1 * nominal_face {
        ctx.state.warnings.insert(
            ctx.feature,
            format!("{} expects a {:.2} mm {}; the face is Ø{:.2} mm", rt.name, nominal_face, if internal { "hole" } else { "shaft" }, 2.0 * tf.radius),
        );
    }
    // Start at the free end (or the far end when flipped / both alike).
    let mut start_hi = tf.free[1] && !tf.free[0];
    if p.flip {
        start_hi = !start_hi;
    }
    let (t_start, dir) = if start_hi { (tf.extent[1], -tf.dir) } else { (tf.extent[0], tf.dir) };
    let free = if start_hi { [tf.free[1], tf.free[0]] } else { tf.free };
    let full = tf.extent[1] - tf.extent[0];
    let (mut length, reaches_end) = match &p.length {
        ThreadLength::Full => (full, true),
        ThreadLength::Blind(l) => {
            let l = ctx.eval.length(l)?;
            if l <= 0.0 {
                return Err(RegenError::Invalid("thread length must be positive".into()));
            }
            (l.min(full), l >= full - 1e-9)
        }
    };
    let pitch = rt.geometry.pitch;
    if reaches_end && !free[1] {
        length -= (0.02 * pitch).min(0.5 * length); // never coplanar with a shoulder / hole bottom
    }
    if !length.is_finite() || length <= 1e-6 {
        return Err(RegenError::Invalid("cylindrical face is too short to thread".into()));
    }
    let starts = ctx.eval.count(&p.starts)?;
    let origin = tf.origin + tf.dir * t_start;
    let sign = if internal { 1.0 } else { -1.0 };
    let label = format!("{}{} - {:.2} mm", rt.name, if starts > 1 { format!(" ({starts} starts)") } else { String::new() }, length);
    if p.mode == ThreadMode::Cosmetic {
        ctx.state.cosmetic_threads.push(CosmeticThread {
            feature: ctx.feature,
            body: face.body,
            origin,
            dir,
            radius: tf.radius,
            root_radius: tf.radius + sign * rt.geometry.depth,
            length,
            pitch,
            internal,
            label,
        });
        return Ok(());
    }
    let raw_runout = if p.runout.as_str().trim().is_empty() { 1.5 * pitch } else { ctx.eval.length(&p.runout)?.max(0.0) };
    let runout_cap = if !free[0] && !(reaches_end && free[1]) { 0.45 * length } else { 0.85 * length };
    let runout = raw_runout.min(runout_cap);
    let tool = ThreadTool {
        internal,
        radius: tf.radius,
        geometry: rt.geometry,
        starts,
        hand: p.hand.sign(),
        length,
        extend: [if free[0] { 0.5 * pitch } else { 0.0 }, if reaches_end && free[1] { 0.5 * pitch } else { 0.0 }],
        chamfer: [p.chamfer && free[0], p.chamfer && reaches_end && free[1]],
        runout: [if free[0] { 0.0 } else { runout }, if reaches_end && free[1] { 0.0 } else { runout }],
    };
    let local = build_thread_tool(ctx.feature.0, &tool).map_err(|e| RegenError::Invalid(e.to_string()))?;
    let frame = Plane::from_normal(origin, dir);
    let solid = cad_mech::build::place(&local, &frame.to_matrix());
    let op = BodyOp { kind: OpKind::Remove, targets: vec![face.body] };
    apply(ctx.state, ctx.feature, &op, vec![solid])
}
