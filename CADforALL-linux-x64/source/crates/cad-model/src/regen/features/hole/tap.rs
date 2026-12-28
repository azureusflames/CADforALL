//! Threads of tapped holes, via the Thread feature machinery (cad-mech
//! thread tool for modeled threads, a cosmetic thread otherwise).

use super::place::HoleSite;
use crate::feature::ThreadMode;
use crate::ids::{BodyId, FeatureId};
use crate::regen::error::{RResult, RegenError};
use crate::regen::state::CosmeticThread;
use cad_core::{FaceTag, Plane};
use cad_kernel::Solid;
use cad_mech::build::{build_thread_tool, place, ThreadTool};
use cad_mech::hole::{face_index, part, thread_designation, HoleDims};
use cad_mech::thread::{ThreadForm, ThreadGeometry};

/// One hole's thread: where it starts (from the entry), how long, and
/// whether it runs out of the material at its end.
#[derive(Clone, Copy, Debug)]
pub struct TapRun {
    pub start: f64,
    pub length: f64,
    pub reaches_exit: bool,
}

pub enum TapOutput {
    Tool(Solid),
    Cosmetic(CosmeticThread),
}

/// Thread tool (modeled) or cosmetic thread for hole `index`.
pub fn tap(feature: FeatureId, index: usize, dims: &HoleDims, site: &HoleSite, run: &TapRun, mode: ThreadMode, body: Option<BodyId>) -> RResult<TapOutput> {
    let t = dims.thread.as_ref().ok_or_else(|| RegenError::Invalid("tapped hole needs a thread size".into()))?;
    if !run.length.is_finite() || run.length <= 1e-6 {
        return Err(RegenError::Invalid("tapped hole thread length must be positive".into()));
    }
    let pitch = t.pitch;
    let origin = site.origin + site.dir * run.start;
    let label = format!("{} - {:.2} mm", thread_designation(dims).unwrap_or_else(|| t.name.clone()), run.length);
    if mode == ThreadMode::Cosmetic {
        return Ok(TapOutput::Cosmetic(CosmeticThread {
            feature,
            body: body.unwrap_or(BodyId(0)),
            origin,
            dir: site.dir,
            radius: dims.diameter / 2.0,
            root_radius: t.major / 2.0,
            length: run.length,
            pitch,
            internal: true,
            label,
        }));
    }
    let geometry = ThreadGeometry::new(ThreadForm::Iso60, pitch, true).map_err(|e| RegenError::Invalid(e.to_string()))?;
    let end_runout = if run.reaches_exit { 0.0 } else { (1.5 * pitch).min(0.85 * run.length) };
    let tool = ThreadTool {
        internal: true,
        // The groove is measured from the basic minor Ø (major comes out exact);
        // anything between that and a slightly larger tap drill is air.
        radius: t.minor_internal().min(dims.diameter) / 2.0,
        geometry,
        starts: 1,
        hand: 1.0,
        length: run.length,
        extend: [0.5 * pitch, if run.reaches_exit { 0.5 * pitch } else { 0.0 }],
        chamfer: [false, false],
        runout: [0.0, end_runout],
    };
    let local = build_thread_tool(feature.0, &tool).map_err(|e| RegenError::Invalid(e.to_string()))?;
    let local = local.retagged(|f| FaceTag { index: face_index(index, part::THREAD | (f.index & 0x7f)), ..f });
    Ok(TapOutput::Tool(place(&local, &Plane::from_normal(origin, site.dir).to_matrix())))
}
