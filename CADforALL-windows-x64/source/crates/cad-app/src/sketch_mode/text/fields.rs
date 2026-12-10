//! Shared egui widgets for text style options (tool options and properties).

use cad_sketch::{HAlign, VAlign};

/// Bundled families plus installed system fonts (scanned once, lazily).
fn system_fonts() -> &'static [cad_text::SystemFont] {
    static F: std::sync::OnceLock<Vec<cad_text::SystemFont>> = std::sync::OnceLock::new();
    F.get_or_init(cad_text::list_system_fonts)
}

/// Display name of a font value (family name or the file stem of a path).
pub fn font_label(font: &str) -> String {
    if cad_text::builtin_families().iter().any(|f| f.eq_ignore_ascii_case(font)) {
        return font.to_string();
    }
    std::path::Path::new(font).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| font.to_string())
}

/// Font picker: builtin families, then system fonts (by file). Returns true on change.
pub fn font_combo(ui: &mut egui::Ui, id: &str, font: &mut String) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt(id).selected_text(font_label(font)).width(170.0).show_ui(ui, |ui| {
        for f in cad_text::builtin_families() {
            changed |= ui.selectable_value(font, f.to_string(), f).changed();
        }
        ui.separator();
        ui.label(egui::RichText::new("Installed fonts").weak());
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for f in system_fonts() {
                let v = f.path.to_string_lossy().into_owned();
                changed |= ui.selectable_value(font, v.clone(), &f.name).on_hover_text(v).changed();
            }
        });
    });
    changed
}

pub fn align_row(ui: &mut egui::Ui, h: &mut HAlign, v: &mut VAlign) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label("Align");
        for a in HAlign::ALL {
            changed |= ui.selectable_value(h, a, a.label()).changed();
        }
    });
    ui.horizontal(|ui| {
        ui.label("Anchor at");
        for a in VAlign::ALL {
            changed |= ui.selectable_value(v, a, a.label()).changed();
        }
    });
    changed
}
