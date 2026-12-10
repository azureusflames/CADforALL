//! Selected-entity information.

use crate::sketch_mode::api::{SketchEvent, SketchHit};
use crate::sketch_mode::describe::entity_label;
use crate::sketch_mode::editor::SketchEditor;
use cad_sketch::Geometry;
use egui::RichText;

impl SketchEditor {
    pub(super) fn selection_ui(&mut self, ui: &mut egui::Ui) -> Vec<SketchEvent> {
        let mut ev = vec![];
        if self.sel.entities.is_empty() {
            return ev;
        }
        ui.label(RichText::new(format!("Selection ({})", self.sel.entities.len())).strong());
        let mut unselect = None;
        for id in self.sel.entities.clone() {
            let Some(e) = self.sketch.entities.get(&id) else { continue };
            let mut text = entity_label(&self.sketch, id);
            match &e.geom {
                Geometry::Point { pos } => text += &format!("  ({}, {})", self.units.fmt_length(pos.x), self.units.fmt_length(pos.y)),
                Geometry::Line { .. } => {
                    if let Some((a, b)) = self.sketch.line_endpoints(id) {
                        text += &format!("  length {}", self.units.fmt_length((b - a).length()));
                    }
                }
                Geometry::Circle { .. } | Geometry::Arc { .. } => {
                    if let Some((_, r)) = self.sketch.circle_of(id) {
                        text += &format!("  radius {}", self.units.fmt_length(r));
                    }
                }
                _ => {}
            }
            if e.construction {
                text += "  (construction)";
            }
            if e.external {
                text += "  (projected)";
            }
            if self.report.is_entity_fully_constrained(id) {
                text += "  ✔";
            }
            ui.horizontal(|ui| {
                let r = ui.selectable_label(true, text);
                if r.hovered() {
                    self.hover = Some(SketchHit::Entity(id));
                }
                if r.clicked() {
                    unselect = Some(id);
                }
            });
        }
        if let Some(id) = unselect {
            self.sel.toggle(SketchHit::Entity(id));
        }
        ui.horizontal(|ui| {
            if ui.button("Delete").clicked() {
                self.handle_action(crate::input::Action::Delete);
            }
            if ui.button("Toggle construction").clicked() {
                self.handle_action(crate::input::Action::SketchConstruction);
            }
        });
        ev.extend(std::mem::take(&mut self.pending));
        ui.separator();
        ev
    }
}
