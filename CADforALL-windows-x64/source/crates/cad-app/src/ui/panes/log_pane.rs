//! Log / error pane.

use crate::app::state::AppState;
use crate::commands::Level;
use crate::ui::toasts::level_color;
use egui::RichText;

pub fn show(ui: &mut egui::Ui, s: &mut AppState) {
    s.log.unread_errors = 0;
    ui.horizontal(|ui| {
        ui.label(format!("{} entries", s.log.entries.len()));
        if ui.button("Clear").clicked() {
            s.log.clear();
        }
        if ui.button("Copy all").clicked() {
            let text: String = s.log.entries.iter().map(|e| format!("[{:8.1}] {}: {}\n", e.time, e.level.label(), e.text)).collect();
            ui.ctx().copy_text(text);
        }
    });
    ui.separator();
    for e in s.log.entries.iter().rev() {
        let col = if e.level == Level::Info { s.theme.ui.text } else { level_color(&s.theme, e.level) };
        ui.label(RichText::new(format!("[{:8.1}s] {:7} {}", e.time, e.level.label(), e.text)).monospace().color(col));
    }
}
