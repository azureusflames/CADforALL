//! Variables pane: document variables (name, expression, value, description)
//! with add / edit / rename / delete; errors shown inline.

use super::ModelBackend;
use crate::backend::UiCtx;
use crate::commands::{AppCommand, Notification};
use cad_expr::DocUnits;
use egui::RichText;

type VarEdit = Box<dyn FnOnce(&mut ModelBackend) -> Result<(), String>>;

#[derive(Default)]
pub struct VariablesUi {
    new_name: String,
    new_expr: String,
    /// Row being edited: (original name, name, expression, description).
    editing: Option<(String, String, String, String)>,
    error: Option<String>,
}

/// One row as displayed.
pub struct VarRow {
    pub name: String,
    pub expr: String,
    pub value: Result<String, String>,
    pub description: String,
}

pub fn rows(doc: &cad_model::Document) -> Vec<VarRow> {
    let units = DocUnits::new(doc.units.length, doc.units.angle);
    let mut t = doc.variables.clone();
    t.evaluate_all(units);
    t.iter()
        .map(|v| VarRow {
            name: v.name().to_owned(),
            expr: v.expression().to_owned(),
            value: match (v.value(), v.error()) {
                (_, Some(e)) => Err(e.to_string()),
                (Some(q), None) => Ok(cad_expr::format_quantity(q, units, 4)),
                (None, None) => Err("not evaluated".into()),
            },
            description: v.description().unwrap_or_default().to_owned(),
        })
        .collect()
}

impl ModelBackend {
    /// Apply an edit to the variable table as one undo step (validated first).
    pub(crate) fn edit_variables(&mut self, label: &str, f: impl FnOnce(&mut cad_expr::VariableTable) -> Result<(), String>) -> Result<(), String> {
        let mut t = self.session.doc.variables.clone();
        f(&mut t)?;
        self.session.edit(label, |d| d.variables = t);
        self.sync.force = true;
        Ok(())
    }

    pub(crate) fn variables_pane(&mut self, ui: &mut egui::Ui, ctx: &mut UiCtx) {
        let theme = ctx.theme;
        if self.editing_live() {
            ui.label(RichText::new("Finish the current feature to edit variables.").color(theme.ui.text_weak));
        }
        let rows = rows(&self.session.doc);
        let mut action: Option<VarEdit> = None;
        let mut cancel = false;
        egui::Grid::new("vars_grid").num_columns(4).striped(true).spacing([8.0, 4.0]).show(ui, |ui| {
            for h in ["Name", "Expression", "Value", ""] {
                ui.label(RichText::new(h).strong());
            }
            ui.end_row();
            for r in &rows {
                let editing = self.vars.editing.as_ref().is_some_and(|e| e.0 == r.name);
                if editing {
                    let e = self.vars.editing.as_mut().unwrap();
                    ui.add(egui::TextEdit::singleline(&mut e.1).desired_width(80.0));
                    ui.add(egui::TextEdit::singleline(&mut e.2).desired_width(120.0));
                    ui.add(egui::TextEdit::singleline(&mut e.3).hint_text("description").desired_width(100.0));
                    ui.horizontal(|ui| {
                        if ui.small_button("OK").clicked() {
                            let (old, name, expr, desc) = e.clone();
                            action = Some(Box::new(move |b: &mut Self| {
                                b.edit_variables("Edit variable", |t| {
                                    if name.trim() != old {
                                        t.rename(&old, name.trim()).map_err(|e| e.to_string())?;
                                    }
                                    t.set(name.trim(), &expr).map_err(|e| e.to_string())?;
                                    t.set_description(name.trim(), (!desc.trim().is_empty()).then_some(desc.trim())).map_err(|e| e.to_string())
                                })
                            }));
                        }
                        if ui.small_button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                } else {
                    ui.label(format!("#{}", r.name)).on_hover_text(&r.description);
                    ui.label(&r.expr);
                    match &r.value {
                        Ok(v) => ui.label(v),
                        Err(e) => ui.colored_label(theme.ui.error, "error").on_hover_text(e),
                    };
                    ui.horizontal(|ui| {
                        if ui.small_button("Edit").clicked() {
                            self.vars.editing = Some((r.name.clone(), r.name.clone(), r.expr.clone(), r.description.clone()));
                        }
                        if ui.small_button("Delete").clicked() {
                            let n = r.name.clone();
                            action = Some(Box::new(move |b: &mut Self| b.edit_variables("Delete variable", |t| t.remove(&n).map(|_| ()).map_err(|e| e.to_string()))));
                        }
                    });
                }
                ui.end_row();
                if let Err(e) = &r.value {
                    ui.label("");
                    ui.colored_label(theme.ui.error, e);
                    ui.end_row();
                }
            }
        });
        if cancel {
            self.vars.editing = None;
        }
        ui.separator();
        ui.label(RichText::new("New variable").strong());
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.vars.new_name).hint_text("name").desired_width(80.0));
            ui.add(egui::TextEdit::singleline(&mut self.vars.new_expr).hint_text("e.g. 25 mm or #w/2").desired_width(140.0));
            if ui.button("Add").clicked() {
                let (n, e) = (self.vars.new_name.trim().to_owned(), self.vars.new_expr.trim().to_owned());
                action = Some(Box::new(move |b: &mut Self| {
                    if b.session.doc.variables.contains(&n) {
                        return Err(format!("variable '{n}' already exists"));
                    }
                    b.edit_variables("Add variable", |t| t.set(&n, &e).map_err(|e| e.to_string()))
                }));
            }
        });
        if let Some(e) = &self.vars.error {
            ui.colored_label(theme.ui.error, e);
        }
        if let Some(a) = action {
            if self.editing_live() {
                ctx.queue.push(AppCommand::Notify(Notification::info("Finish the current feature first")));
                return;
            }
            match a(self) {
                Ok(()) => {
                    self.vars = VariablesUi::default();
                }
                Err(e) => self.vars.error = Some(e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_show_values_and_errors() {
        let mut b = ModelBackend::default();
        b.edit_variables("x", |t| t.set("w", "20 mm").map_err(|e| e.to_string())).unwrap();
        b.edit_variables("x", |t| t.set("h", "#w / 2").map_err(|e| e.to_string())).unwrap();
        let r = rows(&b.session.doc);
        assert_eq!(r.len(), 2);
        assert!(r[1].value.as_ref().unwrap().contains("10"));
        assert!(b.edit_variables("x", |t| t.set("bad", "#nope").map_err(|e| e.to_string())).is_err());
        assert!(b.session.history.can_undo());
    }
}
