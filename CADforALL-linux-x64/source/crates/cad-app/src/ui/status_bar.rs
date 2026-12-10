//! Bottom status bar: hover/selection info, solver status, cursor position, units.

use crate::app::state::AppState;
use crate::backend::SolverStatus;
use crate::settings::units::angle_suffix;
use egui::RichText;

pub fn show(ui: &mut egui::Ui, s: &mut AppState) {
    ui.horizontal(|ui| {
        let sel = &s.highlights.selected;
        let text = match (sel.len(), s.highlights.hovered) {
            (0, Some(h)) => h.label(),
            (0, None) => "Ready".to_owned(),
            (1, _) => format!("Selected: {}", sel[0].label()),
            (n, _) => format!("{n} items selected"),
        };
        ui.label(text);
        if s.dialog.as_ref().is_some_and(|d| d.active_selection.is_some()) {
            ui.separator();
            ui.label(RichText::new("Selecting for dialog").color(s.theme.ui.accent));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let u = &s.settings.units;
            if ui.button(format!("{} / {}", u.length.suffix(), angle_suffix(u.angle))).on_hover_text("Units (click for settings)").clicked() {
                s.settings_window.open_page(crate::ui::settings_window::Page::Units);
            }
            ui.separator();
            if let Some(p) = s.cursor_world {
                ui.label(RichText::new(format!("{}  {}  {}", u.fmt_length(p.x), u.fmt_length(p.y), u.fmt_length(p.z))).monospace());
                ui.separator();
            }
            let solver = s.backend.view().solver;
            let col = match solver {
                SolverStatus::Failed(_) | SolverStatus::OverConstrained => s.theme.ui.error,
                SolverStatus::UnderConstrained { .. } => s.theme.sketch.under_constrained,
                SolverStatus::Solved => s.theme.ui.success,
                _ => s.theme.ui.text_weak,
            };
            ui.label(RichText::new(solver.label()).color(col));
        });
    });
}
