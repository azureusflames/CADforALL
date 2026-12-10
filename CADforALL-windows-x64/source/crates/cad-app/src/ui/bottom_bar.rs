//! Combined bottom bar: document tabs (left half) | status (right half),
//! separated by a visible divider. Replaces the former separate tab strip and
//! status bar so the status line no longer takes its own row.

use crate::app::state::AppState;
use crate::ui::{doc_tabs, status_bar};
use egui::{Rect, Stroke, UiBuilder};

/// Total bar height in points: the old tab strip (28 pt tabs + 2×2 pt margin
/// = 32 pt) plus 4 pt, as requested.
pub const HEIGHT: f32 = 36.0;
const DIVIDER_W: f32 = 2.0;

pub fn show(ui: &mut egui::Ui, s: &mut AppState, show_tabs: bool, show_status: bool) {
    let full = ui.max_rect();
    let (left, right) = match (show_tabs, show_status) {
        (true, true) => {
            let mid = full.center().x;
            let l = Rect::from_min_max(full.min, egui::pos2(mid - DIVIDER_W, full.max.y));
            let r = Rect::from_min_max(egui::pos2(mid + DIVIDER_W, full.min.y), full.max);
            ui.painter().line_segment(
                [egui::pos2(mid, full.min.y - 2.0), egui::pos2(mid, full.max.y + 2.0)],
                Stroke::new(DIVIDER_W, s.theme.ui.border),
            );
            (Some(l), Some(r))
        }
        (true, false) => (Some(full), None),
        (false, true) => (None, Some(full)),
        (false, false) => (None, None),
    };
    if let Some(r) = left {
        ui.scope_builder(UiBuilder::new().max_rect(r.shrink2(egui::vec2(6.0, 4.0))), |ui| {
            ui.set_clip_rect(r.expand2(egui::vec2(0.0, 2.0)));
            doc_tabs::show(ui, s);
        });
    }
    if let Some(r) = right {
        ui.scope_builder(UiBuilder::new().max_rect(r.shrink2(egui::vec2(8.0, 4.0))), |ui| {
            ui.set_clip_rect(r.expand2(egui::vec2(0.0, 2.0)));
            status_bar::show(ui, s);
        });
    }
}
