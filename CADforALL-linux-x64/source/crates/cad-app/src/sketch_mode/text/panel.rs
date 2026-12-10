//! Properties of a selected text entity (editable, one undo step per change).

use super::fields::{align_row, font_combo};
use crate::sketch_mode::api::SketchEvent;
use crate::sketch_mode::dim_value::parse_length;
use crate::sketch_mode::editor::SketchEditor;
use cad_sketch::{Geometry, SketchText};
use egui::RichText;

impl SketchEditor {
    /// Text properties for every selected text entity.
    pub(in crate::sketch_mode) fn text_ui(&mut self, ui: &mut egui::Ui) -> Vec<SketchEvent> {
        let mut ev = vec![];
        let ids: Vec<u64> = self.sel.entities.iter().copied().filter(|id| self.sketch.geometry(*id).is_some_and(|g| g.is_text())).collect();
        for id in ids {
            let Some(orig) = self.sketch.geometry(id).and_then(|g| g.as_text()).cloned() else { continue };
            let mut t = orig.clone();
            ui.label(RichText::new("Text").strong());
            ui.add(egui::TextEdit::multiline(&mut t.text).desired_rows(2).desired_width(f32::INFINITY));
            let mut h = if t.height_expr.is_empty() { self.units.fmt_length(t.height) } else { t.height_expr.clone() };
            let key = ui.scope_id().with(("text_height", id));
            let mut buf: String = ui.data_mut(|d| d.get_temp::<String>(key)).unwrap_or_else(|| h.clone());
            ui.horizontal(|ui| {
                ui.label("Height (cap)");
                let r = ui.add(egui::TextEdit::singleline(&mut buf).desired_width(110.0));
                if r.lost_focus() {
                    h = buf.clone();
                    ui.data_mut(|d| d.remove::<String>(key));
                } else {
                    ui.data_mut(|d| d.insert_temp(key, buf.clone()));
                }
            });
            match parse_length(&h, &self.units, &self.vars) {
                Ok(v) if v > 0.0 => {
                    if h.contains('#') {
                        t.height_expr = h.trim().to_string();
                    } else if (v - orig.height).abs() > 1e-12 || !orig.height_expr.is_empty() {
                        t.height_expr.clear();
                    }
                    t.height = v;
                }
                _ => {
                    ui.colored_label(ui.visuals().error_fg_color, "invalid height");
                }
            }
            ui.horizontal(|ui| {
                ui.label("Font");
                font_combo(ui, &format!("text_font_{id}"), &mut t.font);
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut t.bold, "Bold");
                ui.checkbox(&mut t.italic, "Italic");
            });
            align_row(ui, &mut t.halign, &mut t.valign);
            let mut deg = t.rotation.to_degrees();
            ui.horizontal(|ui| {
                ui.label("Rotation");
                ui.add(egui::DragValue::new(&mut deg).suffix("°").speed(1.0));
                ui.label("Spacing");
                ui.add(egui::DragValue::new(&mut t.spacing).speed(0.05).suffix(" mm"));
            });
            t.rotation = deg.to_radians();
            if let Err(e) = t.layout(cad_core::DVec2::ZERO) {
                ui.colored_label(ui.visuals().error_fg_color, e.to_string());
            }
            ui.label(RichText::new("Position: constrain the anchor point; angle: dimension the text against a line, or make it horizontal.").weak());
            if t != orig {
                ev.extend(self.set_text(id, t));
            }
            ui.separator();
        }
        ev
    }

    fn set_text(&mut self, id: u64, t: SketchText) -> Vec<SketchEvent> {
        self.edit_sketch(|sk| match sk.entities.get_mut(&id).map(|e| &mut e.geom) {
            Some(Geometry::Text(old)) => {
                *old = t;
                true
            }
            _ => false,
        })
    }
}
