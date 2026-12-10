//! Interface page: scale, toolbar, fonts.

use super::widgets::*;
use super::Changes;
use crate::settings::fonts::BUNDLED_FONTS;
use crate::settings::Settings;
use crate::theme::visuals::MIN_FONT_SIZE;

pub fn show(ui: &mut egui::Ui, s: &mut Settings, ch: &mut Changes) {
    let before = s.ui.clone();
    grid(ui, "ui", |ui| {
        row_drag(ui, "UI scale", &mut s.ui.scale, 0.6..=3.0, 0.01, "x", ch);
        row_check(ui, "Toolbar labels", &mut s.ui.toolbar_labels, ch);
        row_drag(ui, "Toolbar icon size", &mut s.ui.toolbar_icon_size, 16.0..=48.0, 0.2, " px", ch);
        row_combo(ui, "Max toolbar rows", &mut s.ui.toolbar_rows, &[1, 2, 3], |n| n.to_string(), ch);
    });
    ui.add_space(10.0);
    ui.heading("Fonts");
    let f = &mut s.ui.fonts;
    grid(ui, "fonts", |ui| {
        ui.label("UI font");
        font_combo(ui, "prop_font", &mut f.proportional, ch);
        ui.end_row();
        ui.label("Monospace font");
        font_combo(ui, "mono_font", &mut f.monospace, ch);
        ui.end_row();
        ui.label("Custom font file (.ttf/.otf)");
        ui.horizontal(|ui| {
            if ui.add(egui::TextEdit::singleline(&mut f.custom_font_path).desired_width(240.0).hint_text("optional local path")).lost_focus() {
                ch.any = true;
            }
            if ui.button("Browse…").clicked()
                && let Some(p) = rfd::FileDialog::new().add_filter("Fonts", &["ttf", "otf", "ttc"]).pick_file() {
                    f.custom_font_path = p.display().to_string();
                    ch.any = true;
                }
            if !f.custom_font_path.is_empty() && ui.button("Clear").clicked() {
                f.custom_font_path.clear();
                ch.any = true;
            }
        });
        ui.end_row();
        row_check(ui, "Use custom font for monospace too", &mut f.custom_for_monospace, ch);
        let r = MIN_FONT_SIZE..=40.0;
        row_drag(ui, "Small text", &mut f.small_size, r.clone(), 0.1, " pt", ch);
        row_drag(ui, "Body text", &mut f.body_size, r.clone(), 0.1, " pt", ch);
        row_drag(ui, "Buttons", &mut f.button_size, r.clone(), 0.1, " pt", ch);
        row_drag(ui, "Headings", &mut f.heading_size, r.clone(), 0.1, " pt", ch);
        row_drag(ui, "Monospace", &mut f.monospace_size, r, 0.1, " pt", ch);
    });
    ui.label(format!("Text is never smaller than {MIN_FONT_SIZE} pt."));
    if s.ui != before {
        ch.style = true;
    }
}

fn font_combo(ui: &mut egui::Ui, id: &str, v: &mut String, ch: &mut Changes) {
    egui::ComboBox::from_id_salt(id).selected_text(v.as_str()).show_ui(ui, |ui| {
        for f in BUNDLED_FONTS {
            if ui.selectable_label(v == f, f).clicked() && v != f {
                *v = f.to_owned();
                ch.any = true;
            }
        }
    });
}
