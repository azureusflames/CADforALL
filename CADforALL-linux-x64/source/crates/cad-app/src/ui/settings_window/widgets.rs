//! Small labelled setting rows that report changes.

use super::Changes;

pub fn grid(ui: &mut egui::Ui, id: &str, f: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id).num_columns(2).spacing([16.0, 8.0]).striped(true).show(ui, f);
}

pub fn row_check(ui: &mut egui::Ui, label: &str, v: &mut bool, ch: &mut Changes) {
    ui.label(label);
    if ui.checkbox(v, "").changed() {
        ch.any = true;
    }
    ui.end_row();
}

pub fn row_drag<T: egui::emath::Numeric>(ui: &mut egui::Ui, label: &str, v: &mut T, range: std::ops::RangeInclusive<T>, speed: f64, suffix: &str, ch: &mut Changes) {
    ui.label(label);
    if ui.add(egui::DragValue::new(v).range(range).speed(speed).suffix(suffix)).changed() {
        ch.any = true;
    }
    ui.end_row();
}

pub fn row_slider(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, ch: &mut Changes) {
    ui.label(label);
    if ui.add(egui::Slider::new(v, range)).changed() {
        ch.any = true;
    }
    ui.end_row();
}

/// Combo box over a fixed list of values.
pub fn row_combo<T: PartialEq + Copy>(ui: &mut egui::Ui, label: &str, v: &mut T, all: &[T], name: impl Fn(T) -> String, ch: &mut Changes) {
    ui.label(label);
    egui::ComboBox::from_id_salt(label).selected_text(name(*v)).width(240.0).show_ui(ui, |ui| {
        for x in all {
            if ui.selectable_label(*v == *x, name(*x)).clicked() && *v != *x {
                *v = *x;
                ch.any = true;
            }
        }
    });
    ui.end_row();
}
