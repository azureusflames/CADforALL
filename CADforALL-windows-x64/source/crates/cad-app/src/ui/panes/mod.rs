//! Dockable panes rendered through egui_tiles.

pub mod feature_tree;
pub mod log_pane;
pub mod properties;
pub mod viewport;

use crate::app::state::AppState;
use crate::ui::layout::{set_tile_visible, Pane};
use egui_tiles::{Behavior, TileId, Tiles, UiResponse};

pub struct PaneBehavior<'a> {
    pub state: &'a mut AppState,
}

impl Behavior<Pane> for PaneBehavior<'_> {
    fn pane_ui(&mut self, ui: &mut egui::Ui, _tile: TileId, pane: &mut Pane) -> UiResponse {
        match pane {
            Pane::Viewport => viewport::show(ui, self.state),
            Pane::FeatureTree => framed(ui, |ui| feature_tree::show(ui, self.state)),
            Pane::Properties => framed(ui, |ui| properties::show(ui, self.state)),
            Pane::Log => framed(ui, |ui| log_pane::show(ui, self.state)),
            Pane::Variables => framed(ui, |ui| {
                let s = &mut *self.state;
                let selection = s.highlights.selected.clone();
                let mut u = crate::backend::UiCtx { theme: &s.theme, settings: &s.settings, selection: &selection, queue: &mut s.queue };
                s.backend.pane_ui(crate::backend::BackendPane::Variables, ui, &mut u);
            }),
        }
        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &Pane) -> egui::WidgetText {
        match pane {
            Pane::Log if self.state.log.unread_errors > 0 => format!("Log ({})", self.state.log.unread_errors).into(),
            p => p.title().into(),
        }
    }

    /// No close buttons on tabs: panes are shown/hidden with the highlighted
    /// toggles in the View menu (docs/ISSUES.md #8); tabs can still be dragged.
    fn is_tab_closable(&self, _tiles: &Tiles<Pane>, _tile_id: TileId) -> bool {
        false
    }

    /// View → Lock panes in place: no re-docking by dragging tabs.
    fn is_tile_draggable(&self, _tiles: &Tiles<Pane>, _tile_id: TileId) -> bool {
        !self.state.settings.general.lock_panes
    }

    /// View → Lock panes in place: dividers can't be dragged.
    fn is_container_resizable(&self, _tiles: &Tiles<Pane>, _tile_id: TileId) -> bool {
        !self.state.settings.general.lock_panes
    }

    /// Closing only hides the pane (not reachable from the UI any more).
    fn on_tab_close(&mut self, tiles: &mut Tiles<Pane>, tile_id: TileId) -> bool {
        set_tile_visible(tiles, tile_id, false);
        false
    }

    fn tab_bar_height(&self, _style: &egui::Style) -> f32 {
        28.0
    }

    fn gap_width(&self, _style: &egui::Style) -> f32 {
        5.0
    }

    /// Always-visible divider between panes (accent colour while hovered/dragged).
    fn resize_stroke(&self, ui: &egui::Ui, resize_id: egui::Id, state: egui::HighlightState) -> egui::Stroke {
        ui.resize_line_stroke(resize_id, state, egui::Stroke::new(2.0, self.state.theme.ui.border))
    }

    /// Outline every pane so its boundary is clear.
    fn paint_on_top_of_tile(&self, painter: &egui::Painter, _style: &egui::Style, _tile_id: TileId, rect: egui::Rect) {
        painter.rect_stroke(rect, 2.0, egui::Stroke::new(1.0, self.state.theme.ui.border), egui::StrokeKind::Inside);
    }

    fn simplification_options(&self) -> egui_tiles::SimplificationOptions {
        egui_tiles::SimplificationOptions { all_panes_must_have_tabs: true, ..Default::default() }
    }
}

fn framed(ui: &mut egui::Ui, f: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().inner_margin(6.0).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, f);
    });
}
