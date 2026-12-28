//! The [`SketchEditor`] component: owns the sketch being edited, the active
//! tool, selection, inference state and local undo history.

use super::api::SketchHit;
use super::cursor::Cursor;
use super::dim_edit::DimEdit;
use super::external::External;
use super::gesture::Gesture;
use super::history::History;
use super::selection::Selection;
use super::tools::{self, Tool, ToolKind};
use crate::settings::units::UnitSettings;
use cad_core::{DVec2, Plane};
use cad_expr::Quantity;
use cad_geom::Curve2;
use cad_sketch::{Sketch, SolveReport};
use std::collections::BTreeMap;

/// Interactive 2D sketch editor (hosted by the model wiring in sketch mode).
pub struct SketchEditor {
    pub(super) sketch: Sketch,
    pub(super) plane: Plane,
    pub(super) units: UnitSettings,
    pub(super) vars: BTreeMap<String, Quantity>,
    pub(super) report: SolveReport,
    pub(super) tool: Option<Box<dyn Tool>>,
    pub(super) sel: Selection,
    pub(super) hover: Option<SketchHit>,
    pub(super) cursor: Option<Cursor>,
    pub(super) construction_mode: bool,
    pub(super) gesture: Gesture,
    pub(super) edit: Option<DimEdit>,
    pub(super) ext: External,
    pub(super) history: History,
    pub(super) pixel_size: f64,
    pub(super) status: String,
    pub(super) overlay_id: u64,
    pub(super) show_coincident_glyphs: bool,
    /// Events produced by `handle_action` (returned by the next call that returns events).
    pub(super) pending: Vec<super::SketchEvent>,
}

impl SketchEditor {
    pub fn new(sketch: Sketch, plane: Plane, units: &UnitSettings) -> Self {
        let mut ed = SketchEditor {
            sketch,
            plane,
            units: units.clone(),
            vars: BTreeMap::new(),
            report: cad_sketch::analyze(&Sketch::new()),
            tool: None,
            sel: Selection::default(),
            hover: None,
            cursor: None,
            construction_mode: false,
            gesture: Gesture::default(),
            edit: None,
            ext: External::default(),
            history: History::default(),
            pixel_size: 0.1,
            status: String::new(),
            overlay_id: 0,
            show_coincident_glyphs: false,
            pending: vec![],
        };
        ed.solve();
        let ev = ed.refresh_status();
        ed.pending.extend(ev);
        ed
    }

    pub fn sketch(&self) -> &cad_sketch::Sketch {
        &self.sketch
    }

    /// Projected model edges usable for snapping and the Use (project) tool.
    /// The `u64` is the host's id for the edge.
    pub fn set_external_geometry(&mut self, curves: Vec<(u64, Curve2)>) {
        self.ext.set(curves);
    }

    // ---- additive conveniences beyond the core contract ----

    /// Sketch plane given at construction.
    pub fn plane(&self) -> &Plane {
        &self.plane
    }

    /// Id written into [`crate::scene::SketchOverlay::id`] (default 0).
    pub fn set_overlay_id(&mut self, id: u64) {
        self.overlay_id = id;
    }

    /// Variable values used to preview expressions such as `#w/2` immediately.
    pub fn set_variables(&mut self, vars: BTreeMap<String, Quantity>) {
        self.vars = vars;
    }

    pub fn set_units(&mut self, units: &UnitSettings) {
        self.units = units.clone();
    }

    /// Replace the sketch (e.g. after the host re-evaluated expressions); solves.
    pub fn replace_sketch(&mut self, sketch: Sketch) {
        self.sketch = sketch;
        self.sel.prune(&self.sketch);
        self.solve();
    }

    /// Host edge id -> sketch entity ids created by "use"/snapping on that edge.
    pub fn external_links(&self) -> &BTreeMap<u64, Vec<u64>> {
        &self.ext.links
    }

    /// Last solver report.
    pub fn report(&self) -> &SolveReport {
        &self.report
    }

    /// Current status text.
    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn active_tool(&self) -> ToolKind {
        self.tool.as_ref().map_or(ToolKind::Select, |t| t.kind())
    }

    /// Ordered selection: (entities, constraints).
    pub fn selection(&self) -> (&[u64], &[u64]) {
        (&self.sel.entities, &self.sel.constraints)
    }

    /// True while a dimension value is being typed: the host should send typed
    /// text in [`super::ViewportInput::keys_typed`] and not map keys to shortcuts.
    pub fn wants_keyboard(&self) -> bool {
        self.edit.is_some()
    }

    /// Plane position of the dimension text being edited (to place an inline widget).
    pub fn editing_anchor(&self) -> Option<DVec2> {
        let e = self.edit.as_ref()?;
        self.dim_label(e.constraint)
    }

    /// Drain events queued by [`Self::handle_action`] (they are also returned
    /// by the next `handle_viewport` / `ui_panel` call).
    pub fn take_events(&mut self) -> Vec<super::SketchEvent> {
        std::mem::take(&mut self.pending)
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Switch tools (cancels the current tool's pending input).
    pub fn set_tool(&mut self, kind: ToolKind) -> Vec<super::SketchEvent> {
        let mut ev = self.with_tool(|t, cx| {
            t.escape(cx);
        });
        self.tool = tools::make(kind, &self.sel);
        self.gesture = Gesture::default();
        ev.extend(self.refresh_status());
        ev
    }
}
