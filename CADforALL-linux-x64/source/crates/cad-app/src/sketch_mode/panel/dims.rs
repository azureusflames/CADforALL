//! Dimension value editing in the properties pane.

use crate::sketch_mode::api::SketchEvent;
use crate::sketch_mode::describe::kind_name;
use crate::sketch_mode::dim_value::dimension_text;
use crate::sketch_mode::editor::SketchEditor;
use egui::RichText;

impl SketchEditor {
    pub(super) fn dims_ui(&mut self, ui: &mut egui::Ui) -> Vec<SketchEvent> {
        let mut ev = vec![];
        if let Some(e) = self.edit.clone() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.edit = None;
                return ev;
            }
            let name = self.sketch.constraints.get(&e.constraint).map_or("Dimension", |c| kind_name(&c.kind));
            ui.label(RichText::new(format!("{name} value")).strong());
            let mut text = e.text.clone();
            let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(f32::INFINITY).hint_text("value or expression, e.g. #w/2"));
            if !r.has_focus() && !r.lost_focus() {
                r.request_focus();
            }
            if text != e.text
                && let Some(ed) = self.edit.as_mut()
            {
                ed.text = text;
                ed.fresh = false;
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                ev.extend(self.commit_edit());
            }
            if let Some(err) = &e.error {
                ui.colored_label(ui.visuals().error_fg_color, err);
            }
            ui.horizontal(|ui| {
                if ui.button("Apply").clicked() {
                    ev.extend(self.commit_edit());
                }
                if ui.button("Cancel").clicked() {
                    self.edit = None;
                }
            });
            ui.separator();
        }
        let dims: Vec<u64> = self.sel.constraints.iter().copied().filter(|c| self.sketch.constraints.get(c).is_some_and(|c| c.dimension.is_some())).collect();
        for c in dims {
            let Some(con) = self.sketch.constraints.get(&c).cloned() else { continue };
            let d = con.dimension.clone().unwrap_or_else(|| unreachable!());
            ui.horizontal(|ui| {
                ui.label(format!("{}: {}", kind_name(&con.kind), dimension_text(&con, &self.units)));
                if !d.driven && ui.small_button("Edit").clicked() {
                    ev.extend(self.start_edit(c));
                }
                let label = if d.driven { "Make driving" } else { "Make driven" };
                if ui.small_button(label).clicked() {
                    ev.extend(self.toggle_driven(c));
                }
            });
            if !d.driven && !d.expr.is_empty() {
                ui.label(RichText::new(format!("= {}", d.expr)).weak());
            }
        }
        ev
    }
}
