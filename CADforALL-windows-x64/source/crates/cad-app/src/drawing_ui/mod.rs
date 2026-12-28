//! Drawing editor component: a 2D sheet canvas that replaces the 3D viewport
//! while a drawing tab is active.
//!
//! Host integration (drawing tab active):
//! * central area: `ui(ui, &mut drawing, &sources, &theme)` where `sources`
//!   are the bodies of the drawing's source part studio (`DrawingItem::source`);
//!   geometry is recomputed automatically (background thread) when they change;
//! * properties pane: `ui_panel(ui, &mut drawing)`;
//! * optional: route actions through `handle_action` (Drw* actions, Delete, Escape);
//! * on [`DrawingEvent::Changed`] record an undo step; on
//!   [`DrawingEvent::Export`] show a save dialog and write [`export_bytes`].

mod cache;
pub mod canvas;
mod canvas_ui;
pub mod dims;
pub mod features;
mod hit;
mod hole_callout_ui;
mod panel;
pub mod placement;
pub mod snap;
#[cfg(test)]
mod test_util;
mod toolbar;
pub mod tools;
pub mod types;

pub use types::{export_bytes, DrawingEvent, DrawingExportFormat};

use crate::input::Action;
use crate::theme::Theme;
use cache::GeometryCache;
use cad_core::DVec2;
use cad_drawing::{Drawing, SourceBody, ViewId};
use canvas::CanvasXform;
use tools::views::BaseViewForm;
use tools::{DimKind, DrawTool};

/// Toolbar groups for the drawing context (also shown in the editor's own strip).
pub const DRAWING_TOOLBAR: &[&[Action]] = &[
    &[Action::DrwBaseView, Action::DrwProjectedView, Action::DrwSectionView, Action::DrwDetailView],
    &[Action::DrwDimHorizontal, Action::DrwDimVertical, Action::DrwDimLinear, Action::DrwDimRadius, Action::DrwDimDiameter, Action::DrwDimAngle],
    &[Action::DrwNote, Action::DrwCenterMark, Action::DrwCenterline, Action::DrwToggleHidden],
    &[Action::DrwExportSvg, Action::DrwExportDxf, Action::DrwExportPdf],
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrwSelection {
    pub views: Vec<ViewId>,
    pub annotations: Vec<u64>,
}

impl DrwSelection {
    pub fn clear(&mut self) {
        *self = DrwSelection::default();
    }
    pub fn is_empty(&self) -> bool {
        self.views.is_empty() && self.annotations.is_empty()
    }
}

/// An in-progress primary-button drag on the canvas.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum DragOp {
    View { id: ViewId, last: DVec2, moved: bool },
    Annotation { id: u64, start: DVec2, original: cad_drawing::AnnotationKind, moved: bool },
}

pub struct DrawingEditor {
    pub(crate) xform: CanvasXform,
    pub(crate) fit_pending: bool,
    pub(crate) sheet_dims: (f64, f64),
    pub(crate) cache: GeometryCache,
    pub(crate) tool: DrawTool,
    pub(crate) sel: DrwSelection,
    pub(crate) drag: Option<DragOp>,
    pub(crate) panel_dirty: bool,
    pub(crate) form: BaseViewForm,
    pub(crate) note_text: String,
    pub(crate) cursor: Option<DVec2>,
    /// Hole callouts of the source part studio (set by the backend), offered
    /// as note / leader text.
    pub hole_callouts: Vec<String>,
}

impl Default for DrawingEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl DrawingEditor {
    pub fn new() -> Self {
        DrawingEditor {
            xform: CanvasXform::default(),
            fit_pending: true,
            sheet_dims: (0.0, 0.0),
            cache: GeometryCache::default(),
            tool: DrawTool::Select,
            sel: DrwSelection::default(),
            drag: None,
            panel_dirty: false,
            form: BaseViewForm::default(),
            note_text: String::new(),
            cursor: None,
            hole_callouts: Vec::new(),
        }
    }

    /// Full central-area editor: tool strip + sheet canvas.
    pub fn ui(&mut self, ui: &mut egui::Ui, drawing: &mut Drawing, sources: &[SourceBody], theme: &Theme) -> Vec<DrawingEvent> {
        let mut out = Vec::new();
        toolbar::show(self, ui, drawing, &mut out);
        canvas_ui::show(self, ui, drawing, sources, theme, &mut out);
        out
    }

    /// Properties pane: sheet, title block, selected view / annotation, tool options.
    pub fn ui_panel(&mut self, ui: &mut egui::Ui, drawing: &mut Drawing) -> Vec<DrawingEvent> {
        panel::show(self, ui, drawing)
    }

    /// Start a tool or run a command. Returns false if the action is not a drawing action.
    pub fn handle_action(&mut self, a: Action, drawing: &mut Drawing, events: &mut Vec<DrawingEvent>) -> bool {
        let dim = |kind| DrawTool::Dim { kind, view: None, picks: Vec::new() };
        let tool = match a {
            Action::DrwBaseView => DrawTool::BaseView,
            Action::DrwProjectedView => DrawTool::Projected { parent: self.sel.views.first().copied() },
            Action::DrwSectionView => DrawTool::Section { parent: self.sel.views.first().copied(), line: Vec::new() },
            Action::DrwDetailView => DrawTool::Detail { parent: self.sel.views.first().copied(), center: None, radius: None },
            Action::DrwDimLinear => dim(DimKind::Aligned),
            Action::DrwDimHorizontal | Action::Dimension => dim(DimKind::Horizontal),
            Action::DrwDimVertical => dim(DimKind::Vertical),
            Action::DrwDimRadius => dim(DimKind::Radius),
            Action::DrwDimDiameter => dim(DimKind::Diameter),
            Action::DrwDimAngle => dim(DimKind::Angle),
            Action::DrwNote => DrawTool::Note,
            Action::DrwCenterMark => DrawTool::CenterMark,
            Action::DrwCenterline => DrawTool::Centerline { view: None, first: None },
            Action::DrwToggleHidden => {
                self.toggle_hidden(drawing, events);
                return true;
            }
            Action::DrwExportSvg => return push(events, DrawingEvent::Export(DrawingExportFormat::Svg)),
            Action::DrwExportDxf => return push(events, DrawingEvent::Export(DrawingExportFormat::Dxf)),
            Action::DrwExportPdf | Action::Export => return push(events, DrawingEvent::Export(DrawingExportFormat::Pdf)),
            Action::Escape => {
                let busy = self.tool != DrawTool::Select || !self.sel.is_empty();
                self.tool = DrawTool::Select;
                self.sel.clear();
                return busy;
            }
            Action::Delete => return self.delete_selection(drawing, events),
            Action::SelectAll => {
                self.sel.views = drawing.views.iter().map(|v| v.id).collect();
                self.sel.annotations = drawing.annotations.iter().map(|a| a.id).collect();
                return true;
            }
            Action::ClearSelection => {
                self.sel.clear();
                return true;
            }
            Action::ZoomFit => {
                self.fit_pending = true;
                return true;
            }
            _ => return false,
        };
        events.push(DrawingEvent::Status(tool.hint().to_string()));
        self.tool = tool;
        true
    }

    /// Toggle hidden lines on the selected views (all views when none selected).
    fn toggle_hidden(&mut self, drawing: &mut Drawing, events: &mut Vec<DrawingEvent>) {
        let ids: Vec<ViewId> = if self.sel.views.is_empty() { drawing.views.iter().map(|v| v.id).collect() } else { self.sel.views.clone() };
        let on = !ids.iter().filter_map(|i| drawing.view(*i).ok()).all(|v| v.show_hidden);
        for id in ids {
            if let Ok(v) = drawing.view_mut(id) {
                v.show_hidden = on;
            }
        }
        events.push(DrawingEvent::Changed);
    }

    fn delete_selection(&mut self, drawing: &mut Drawing, events: &mut Vec<DrawingEvent>) -> bool {
        if self.sel.is_empty() {
            return false;
        }
        let anns = std::mem::take(&mut self.sel.annotations);
        drawing.annotations.retain(|a| !anns.contains(&a.id));
        let views = std::mem::take(&mut self.sel.views);
        tools::views::delete_views(drawing, &views);
        events.push(DrawingEvent::Changed);
        true
    }

    /// True while view geometry is being computed in the background.
    pub fn is_computing(&self) -> bool {
        self.cache.is_busy()
    }

    /// Error messages of views that failed to compute.
    pub fn view_errors(&self) -> Vec<(ViewId, String)> {
        self.cache.errors.iter().map(|(k, v)| (*k, v.1.clone())).collect()
    }
}

fn push(events: &mut Vec<DrawingEvent>, e: DrawingEvent) -> bool {
    events.push(e);
    true
}
