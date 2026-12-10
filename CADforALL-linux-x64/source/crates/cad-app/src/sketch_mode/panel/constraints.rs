//! Constraint list: hover to highlight, click to select, ✕ to delete.

use crate::sketch_mode::api::{SketchEvent, SketchHit};
use crate::sketch_mode::describe::{constraint_label, kind_icon};
use crate::sketch_mode::dim_value::dimension_text;
use crate::sketch_mode::editor::SketchEditor;
use egui::RichText;

impl SketchEditor {
    /// Constraints shown: those of the selected entities, else all.
    fn listed_constraints(&self) -> Vec<u64> {
        if self.sel.entities.is_empty() {
            return self.sketch.constraints.keys().copied().collect();
        }
        let mut v: Vec<u64> = self.sel.entities.iter().flat_map(|e| self.sketch.constraints_of(*e)).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    pub(super) fn constraints_ui(&mut self, ui: &mut egui::Ui) -> Vec<SketchEvent> {
        let ids = self.listed_constraints();
        let title = if self.sel.entities.is_empty() { format!("Constraints ({})", ids.len()) } else { format!("Constraints of selection ({})", ids.len()) };
        let mut delete = None;
        let mut select = None;
        let conflicts = self.conflicting().to_vec();
        egui::CollapsingHeader::new(RichText::new(title).strong()).default_open(true).show(ui, |ui| {
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for id in ids {
                    let Some(c) = self.sketch.constraints.get(&id) else { continue };
                    let mut text = constraint_label(&self.sketch, c);
                    if c.dimension.is_some() {
                        text += &format!(" = {}", dimension_text(c, &self.units));
                    }
                    let selected = self.sel.constraints.contains(&id);
                    ui.horizontal(|ui| {
                        crate::icons::icon_ui(ui, kind_icon(&c.kind), 16.0);
                        let mut rt = RichText::new(text);
                        if conflicts.contains(&id) {
                            rt = rt.color(ui.visuals().error_fg_color);
                        }
                        let r = ui.selectable_label(selected, rt);
                        if r.hovered() {
                            self.hover = Some(SketchHit::Constraint(id));
                        }
                        if r.clicked() {
                            select = Some(id);
                        }
                        if ui.small_button("✕").on_hover_text("Delete constraint").clicked() {
                            delete = Some(id);
                        }
                    });
                }
            });
        });
        if let Some(id) = select {
            self.sel.toggle(SketchHit::Constraint(id));
        }
        match delete {
            Some(id) => self.edit_sketch(|sk| cad_sketch::ops::delete_constraint(sk, id)),
            None => vec![],
        }
    }
}
