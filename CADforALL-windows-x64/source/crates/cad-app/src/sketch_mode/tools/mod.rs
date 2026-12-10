//! Drawing / editing tools as small state machines.
//!
//! The editor computes a [`Cursor`] (inference already applied and external
//! snap targets resolved) and forwards clicks to the active [`Tool`] together
//! with a [`ToolCx`] giving mutable access to the sketch. Tools only create
//! geometry and constraints; the editor records undo, solves and reports.

mod arc;
mod circle;
mod corner;
mod dimension;
mod ellipse;
mod kind;
mod line;
mod mirror;
mod modify;
mod offset;
mod pattern;
mod point;
mod polygon;
mod preview;
mod rect;
mod slot;
mod spline;
mod use_edges;

pub use kind::ToolKind;
pub use preview::{preview_by_clone, Preview};

use super::cursor::Cursor;
use super::external::External;
use super::infer::{apply_snaps, InferRequest};
use super::selection::Selection;
use crate::settings::units::UnitSettings;
use cad_core::DVec2;
use cad_expr::Quantity;
use cad_sketch::Sketch;
use std::collections::BTreeMap;

/// Mutable context handed to tools.
pub struct ToolCx<'a> {
    pub sk: &'a mut Sketch,
    pub sel: &'a mut Selection,
    pub ext: &'a mut External,
    pub units: &'a UnitSettings,
    pub vars: &'a BTreeMap<String, Quantity>,
    /// New geometry is construction geometry.
    pub construction: bool,
    /// Set by tools that mutated the sketch.
    pub changed: bool,
    /// Message for the status line (errors, hints).
    pub status: Option<String>,
    /// Start typing a value for this dimension.
    pub edit_dim: Option<u64>,
    /// Return to the select tool.
    pub exit_tool: bool,
}

impl ToolCx<'_> {
    pub fn mark(&mut self) {
        self.changed = true;
    }

    /// New point at the cursor with its inferred constraints.
    pub fn point_at(&mut self, c: &Cursor) -> u64 {
        let p = self.sk.add_point(c.pos);
        self.flag(p);
        apply_snaps(self.sk, &c.snaps, p, None);
        self.mark();
        p
    }

    /// Apply the cursor's snaps to an existing new point (and new curve).
    pub fn snap(&mut self, c: &Cursor, point: u64, curve: Option<u64>) {
        apply_snaps(self.sk, &c.snaps, point, curve);
    }

    /// Apply the construction mode to a freshly created entity (and its points).
    pub fn flag(&mut self, id: u64) {
        if self.construction {
            cad_sketch::ops::convert_to_construction(self.sk, &[id], true);
        }
    }

    pub fn flag_all(&mut self, ids: &[u64]) {
        if self.construction {
            cad_sketch::ops::convert_to_construction(self.sk, ids, true);
        }
    }

    /// Report an operation error.
    pub fn fail(&mut self, what: &str, e: impl std::fmt::Display) {
        self.status = Some(format!("{what}: {e}"));
    }

    pub fn tolerance_eq(a: DVec2, b: DVec2, tol: f64) -> bool {
        (a - b).length() <= tol
    }
}

/// A sketch tool.
pub trait Tool {
    fn kind(&self) -> ToolKind;
    /// Prompt for the status line describing the next expected input.
    fn hint(&self) -> String;
    /// Inference wanted for the next point (`None` = no inference).
    fn inference(&self) -> Option<InferRequest> {
        Some(InferRequest::default())
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor);
    fn double_click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        let _ = c;
        self.finish(cx);
    }
    /// Preview of what the next click would do.
    fn preview(&self, sk: &Sketch, c: &Cursor, cx: &PreviewCx, out: &mut Preview) {
        let _ = (sk, c, cx, out);
    }
    /// Enter: complete a multi-click input. Returns true if consumed.
    fn finish(&mut self, cx: &mut ToolCx) -> bool {
        let _ = cx;
        false
    }
    /// Escape: reset the in-progress input. Returns true if there was one.
    fn escape(&mut self, cx: &mut ToolCx) -> bool {
        let _ = cx;
        false
    }
    /// Tool options in the properties pane. Returns true when options changed.
    fn options_ui(&mut self, ui: &mut egui::Ui, cx: &mut ToolCx) -> bool {
        let _ = (ui, cx);
        false
    }
    /// Set the tool's typed value (e.g. the calibration distance) without the panel.
    fn set_text_input(&mut self, text: &str) {
        let _ = text;
    }
    /// Entities the tool shows as picked (e.g. the first dimension reference).
    fn picked(&self) -> Vec<u64> {
        vec![]
    }
}

/// Read-only context for previews.
pub struct PreviewCx<'a> {
    pub units: &'a UnitSettings,
    pub vars: &'a BTreeMap<String, Quantity>,
    pub construction: bool,
    pub pixel_size: f64,
}

/// Create the tool for `kind` (`None` for [`ToolKind::Select`]).
pub fn make(kind: ToolKind, sel: &Selection) -> Option<Box<dyn Tool>> {
    use ToolKind as K;
    Some(match kind {
        K::Select => return None,
        K::Line => Box::new(line::LineTool::default()),
        K::Rectangle => Box::new(rect::RectTool::new(false)),
        K::CenterRectangle => Box::new(rect::RectTool::new(true)),
        K::Circle => Box::new(circle::CircleTool::new(false)),
        K::Circle3Point => Box::new(circle::CircleTool::new(true)),
        K::Arc3Point => Box::new(arc::Arc3Tool::default()),
        K::TangentArc => Box::new(arc::TangentArcTool::default()),
        K::CenterArc => Box::new(arc::CenterArcTool::default()),
        K::Ellipse => Box::new(ellipse::EllipseTool::default()),
        K::Spline => Box::new(spline::SplineTool::default()),
        K::Polygon => Box::new(polygon::PolygonTool::default()),
        K::Slot => Box::new(slot::SlotTool::default()),
        K::Point => Box::new(point::PointTool),
        K::Trim => Box::new(modify::ModifyTool::new(K::Trim)),
        K::Extend => Box::new(modify::ModifyTool::new(K::Extend)),
        K::Split => Box::new(modify::ModifyTool::new(K::Split)),
        K::Offset => Box::new(offset::OffsetTool::new(sel)),
        K::Fillet => Box::new(corner::CornerTool::new(false)),
        K::Chamfer => Box::new(corner::CornerTool::new(true)),
        K::Mirror => Box::new(mirror::MirrorTool::new(sel)),
        K::LinearPattern => Box::new(pattern::PatternTool::new(false, sel)),
        K::CircularPattern => Box::new(pattern::PatternTool::new(true, sel)),
        K::UseEdges => Box::new(use_edges::UseTool),
        K::Dimension => Box::new(dimension::DimensionTool::default()),
        K::Text => Box::new(crate::sketch_mode::text::TextTool::default()),
        K::CalibrateImage => return None,
    })
}

/// Text input for a tool option with live validation; returns true on change.
pub fn option_field(ui: &mut egui::Ui, label: &str, text: &mut String, valid: Result<(), String>) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        changed = ui.add(egui::TextEdit::singleline(text).desired_width(110.0)).changed();
    });
    if let Err(e) = valid {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
    changed
}
