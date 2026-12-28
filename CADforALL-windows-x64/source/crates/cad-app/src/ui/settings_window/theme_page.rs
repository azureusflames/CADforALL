//! Theme selection and live editing (duplicate, rename, delete, import, export).

use super::Changes;
use crate::commands::Level;
use crate::settings::Settings;
use crate::theme::fields::color_fields;
use crate::theme::Theme;

pub fn show(ui: &mut egui::Ui, s: &mut Settings, theme: &mut Theme, rename: &mut String, ch: &mut Changes) {
    let lib = &mut s.themes;
    let prev_active = lib.active.clone();
    ui.horizontal(|ui| {
        ui.label("Active theme");
        egui::ComboBox::from_id_salt("theme_sel").selected_text(lib.active.clone()).width(200.0).show_ui(ui, |ui| {
            for n in lib.names() {
                if ui.selectable_label(lib.active == n, &n).clicked() {
                    lib.active = n;
                    ch.style = true;
                    ch.any = true;
                }
            }
        });
    });
    let active = lib.active.clone();
    let editable = lib.is_editable(&active);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Duplicate").on_hover_text("Create an editable copy").clicked() {
            lib.duplicate(&active);
            ch.style = true;
            ch.any = true;
        }
        if ui.add_enabled(editable, egui::Button::new("Delete")).clicked() {
            lib.delete(&active);
            ch.style = true;
            ch.any = true;
        }
        if ui.button("Import…").clicked()
            && let Some(p) = rfd::FileDialog::new().add_filter("Theme", &["json"]).pick_file() {
                match lib.import_file(&p) {
                    Ok(n) => {
                        lib.active = n.clone();
                        ch.message = Some((Level::Success, format!("Imported theme '{n}'")));
                        ch.style = true;
                        ch.any = true;
                    }
                    Err(e) => ch.message = Some((Level::Error, format!("Theme import failed: {e}"))),
                }
            }
        if ui.button("Export…").clicked()
            && let Some(p) = rfd::FileDialog::new().add_filter("Theme", &["json"]).set_file_name(format!("{active}.json")).save_file() {
                ch.message = Some(match lib.export_file(&active, &p) {
                    Ok(()) => (Level::Success, format!("Exported theme to {}", p.display())),
                    Err(e) => (Level::Error, format!("Theme export failed: {e}")),
                });
            }
    });
    let active = lib.active.clone();
    if active != prev_active {
        *rename = active.clone();
    }
    if !lib.is_editable(&active) {
        rename.clear();
        ui.label("Built-in themes are read-only — duplicate one to customise it.");
        return;
    }
    ui.horizontal(|ui| {
        ui.label("Name");
        if rename.is_empty() {
            *rename = active.clone();
        }
        ui.text_edit_singleline(rename);
        if ui.button("Rename").clicked() {
            match lib.rename(&active, rename) {
                Ok(()) => {
                    *rename = lib.active.clone();
                    ch.any = true;
                }
                Err(e) => ch.message = Some((Level::Error, e)),
            }
        }
    });
    let Some(t) = lib.custom_mut(&active) else { return };
    let mut changed = false;
    egui::Grid::new("theme_misc").num_columns(2).show(ui, |ui| {
        ui.label("Dark base palette");
        changed |= ui.checkbox(&mut t.dark, "").changed();
        ui.end_row();
        ui.label("Corner radius");
        changed |= ui.add(egui::DragValue::new(&mut t.corner_radius).range(0.0..=12.0).speed(0.1)).changed();
        ui.end_row();
        ui.label("Button border width");
        changed |= ui.add(egui::DragValue::new(&mut t.button_stroke_width).range(1.0..=4.0).speed(0.05)).changed();
        ui.end_row();
    });
    let mut group = "";
    for f in color_fields(t) {
        if f.group != group {
            group = f.group;
            ui.add_space(6.0);
            ui.strong(group);
        }
        ui.horizontal(|ui| {
            changed |= egui::color_picker::color_edit_button_srgba(ui, f.color, egui::color_picker::Alpha::OnlyBlend).changed();
            ui.label(f.label);
        });
    }
    if changed {
        *theme = t.clone();
        ch.style = true;
        ch.any = true;
    }
}
