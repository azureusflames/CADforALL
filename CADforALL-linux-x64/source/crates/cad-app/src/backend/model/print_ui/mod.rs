//! "Analyze for printing" panel: overhang / wall-thickness overlays,
//! summary, orientation suggestions and split-for-bed. Analysis runs on a
//! worker thread; nothing changes the model except the explicit "Apply" /
//! "Create split" buttons (normal undoable features).

mod apply;
mod job;
mod overlay;
#[cfg(test)]
mod ui_tests;
mod window;

use crate::scene::analysis::AnalysisOverlay;
use cad_inspect::print::bed::SplitPlan;
use cad_inspect::print::orient::OrientationCandidate;
use cad_inspect::print::report::OverlayKind;
use cad_inspect::print::PrintSettings;
use cad_model::feature::DowelDef;
use std::sync::Arc;


#[derive(Default)]
pub struct PrintPanel {
    pub open: bool,
    pub settings: PrintSettings,
    /// Settings taken from the app settings once.
    pub loaded: bool,
    /// Settings edited: written back to the app settings next frame.
    pub dirty: bool,
    pub overlay_kind: Option<OverlayKind>,
    results: Option<job::Results>,
    job: Option<job::Job>,
    failed: Option<(u64, PrintSettings)>,
    overlay: Option<Arc<AnalysisOverlay>>,
    overlay_inputs: Option<(u64, OverlayKind)>,
    orientations: Vec<OrientationCandidate>,
    split: Option<SplitPlan>,
    /// Apply orientation by rotating the part (Transform features).
    pub rotate_part: bool,
    pub dowels: bool,
    pub dowel: DowelEdit,
    next_key: u64,
}

/// Dowel parameters as edited (mm).
pub struct DowelEdit {
    pub diameter: f64,
    pub length: f64,
    pub clearance: f64,
}

impl Default for DowelEdit {
    fn default() -> Self {
        DowelEdit { diameter: 4.0, length: 12.0, clearance: 0.15 }
    }
}

impl DowelEdit {
    pub fn def(&self) -> DowelDef {
        let e = |v: f64| cad_model::Expr::new(format!("{v} mm"));
        DowelDef { diameter: e(self.diameter), length: e(self.length), clearance: e(self.clearance), ..DowelDef::default() }
    }
}

impl PrintPanel {
    pub fn overlay(&self) -> Option<Arc<AnalysisOverlay>> {
        if self.open { self.overlay.clone() } else { None }
    }
}
