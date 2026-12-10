//! Tools → Model resolution…: the document's build resolution (ADR-025).
//! Applying it is one undo step and regenerates every part studio; face
//! references do not depend on it.

use super::ModelBackend;
use crate::backend::UiCtx;
use crate::commands::{AppCommand, Notification};
use cad_model::{ModelResolution, ResolutionPreset};

/// Preset combo + custom fields. Returns true if changed.
pub fn resolution_editor(ui: &mut egui::Ui, r: &mut ModelResolution) -> bool {
    let mut changed = false;
    egui::Grid::new("model_resolution_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label("Resolution");
        egui::ComboBox::from_id_salt("model_resolution").selected_text(r.preset.label()).show_ui(ui, |ui| {
            for p in ResolutionPreset::ALL {
                changed |= ui.selectable_value(&mut r.preset, p, format!("{} — {}", p.label(), p.description())).changed();
            }
        });
        ui.end_row();
        if r.preset == ResolutionPreset::Custom {
            ui.label("Chord tolerance");
            changed |= ui
                .add(egui::DragValue::new(&mut r.chord_mm).speed(0.0005).range(cad_kernel::resolution::MIN_CHORD_TOL..=1.0).max_decimals(4).suffix(" mm"))
                .changed();
            ui.end_row();
            ui.label("Angle tolerance");
            changed |= ui.add(egui::DragValue::new(&mut r.angle_deg).speed(0.1).range(0.3..=45.0).suffix(" °")).changed();
            ui.end_row();
        }
    });
    changed
}

impl ModelBackend {
    pub(crate) fn resolution_window(&mut self, ctx: &egui::Context, u: &mut UiCtx) {
        if !self.tools.resolution_open {
            self.tools.resolution_edit = None;
            return;
        }
        let doc_res = self.session.doc.resolution;
        let mut r = self.tools.resolution_edit.unwrap_or(doc_res);
        let tris: usize = self.session.result(self.studio).map(|s| s.bodies.iter().map(|b| b.solid.mesh.triangles.len()).sum()).unwrap_or(0);
        let mut open = true;
        let (mut apply, mut close) = (false, false);
        egui::Window::new("Model resolution").open(&mut open).resizable(false).default_width(420.0).show(ctx, |ui| {
            ui.label("How finely solids are tessellated for display, booleans and measuring. Stored in the document.");
            ui.add_space(6.0);
            resolution_editor(ui, &mut r);
            ui.add_space(6.0);
            ui.label(egui::RichText::new(format!("Current: {} — {} triangles in this part studio", doc_res.summary(), super::export_ui::group(tris))).weak());
            ui.label(egui::RichText::new("Finer resolutions make booleans and rebuilds slower. File exports have their own quality (export dialog).").weak());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                apply = ui.add_enabled(r != doc_res && !self.editing_live(), egui::Button::new("Apply")).clicked();
                close = ui.button("Close").clicked();
            });
        });
        if apply {
            let t = std::time::Instant::now();
            self.session.set_resolution(r);
            self.refresh();
            u.queue.push(AppCommand::Notify(Notification::success(format!("Model resolution: {} (rebuilt in {:.2} s)", r.summary(), t.elapsed().as_secs_f64()))));
        }
        self.tools.resolution_edit = Some(r);
        if !open || close {
            self.tools.resolution_open = false;
            self.tools.resolution_edit = None;
        }
    }
}
