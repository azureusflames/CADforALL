//! Properties-pane content of the sketch editor.

mod constraints;
mod dims;
mod selection;

use super::api::SketchEvent;
use super::editor::SketchEditor;
use egui::RichText;

impl SketchEditor {
    pub fn ui_panel(&mut self, ui: &mut egui::Ui) -> Vec<SketchEvent> {
        let mut ev = std::mem::take(&mut self.pending);
        ev.extend(self.header_ui(ui));
        ui.separator();
        ev.extend(self.tool_ui(ui));
        ev.extend(self.dims_ui(ui));
        ev.extend(self.selection_ui(ui));
        ev.extend(self.text_ui(ui));
        ev.extend(self.underlay_ui(ui));
        ev.extend(self.constraints_ui(ui));
        ev
    }

    fn header_ui(&mut self, ui: &mut egui::Ui) -> Vec<SketchEvent> {
        let mut ev = vec![];
        ui.horizontal(|ui| {
            if ui.button("✔ Finish").on_hover_text("Accept the sketch").clicked() {
                self.handle_action(crate::input::Action::FinishSketch);
            }
            if ui.button("✖ Cancel").on_hover_text("Discard the changes to this sketch").clicked() {
                ev.push(SketchEvent::Cancelled);
            }
            if ui.add_enabled(self.history.can_undo(), egui::Button::new("Undo")).clicked() {
                ev.extend(self.undo());
            }
        });
        let color = match &self.report.status {
            cad_sketch::SolveStatus::FullyConstrained => ui.visuals().text_color(),
            cad_sketch::SolveStatus::UnderConstrained { .. } => ui.visuals().hyperlink_color,
            _ => ui.visuals().error_fg_color,
        };
        ui.label(RichText::new(self.constraint_status()).color(color));
        ev.extend(std::mem::take(&mut self.pending));
        ev
    }

    fn tool_ui(&mut self, ui: &mut egui::Ui) -> Vec<SketchEvent> {
        let kind = self.active_tool();
        ui.label(RichText::new(kind.label()).strong());
        if let Some(t) = &self.tool {
            ui.label(RichText::new(t.hint()).weak());
        } else {
            ui.label(RichText::new("Click to select, drag to move, drag on empty space to box-select").weak());
        }
        ui.checkbox(&mut self.construction_mode, "Construction geometry (Q)");
        ui.checkbox(&mut self.show_coincident_glyphs, "Show coincident glyphs");
        let ev = self.with_tool(|t, cx| {
            t.options_ui(ui, cx);
        });
        ui.separator();
        ev
    }
}
