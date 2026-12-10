//! Mouse navigation page.

use super::widgets::*;
use super::Changes;
use crate::input::mouse::{ModifierReq, MouseBinding, MouseButton, OrbitStyle};
use crate::settings::Settings;

fn binding(ui: &mut egui::Ui, label: &str, b: &mut MouseBinding, ch: &mut Changes) {
    ui.label(label);
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt((label, "mod")).selected_text(b.modifier.label()).show_ui(ui, |ui| {
            for m in ModifierReq::ALL {
                if ui.selectable_label(b.modifier == m, m.label()).clicked() {
                    b.modifier = m;
                    ch.any = true;
                }
            }
        });
        ui.label("+");
        egui::ComboBox::from_id_salt((label, "btn")).selected_text(b.button.label()).show_ui(ui, |ui| {
            for x in MouseButton::ALL {
                if ui.selectable_label(b.button == x, x.label()).clicked() {
                    b.button = x;
                    ch.any = true;
                }
            }
        });
    });
    ui.end_row();
}

pub fn show(ui: &mut egui::Ui, s: &mut Settings, ch: &mut Changes) {
    let m = &mut s.mouse;
    grid(ui, "mouse", |ui| {
        binding(ui, "Orbit", &mut m.orbit, ch);
        binding(ui, "Pan", &mut m.pan, ch);
        binding(ui, "Pan (alternative)", &mut m.pan_alt, ch);
        binding(ui, "Zoom (drag)", &mut m.zoom_drag, ch);
        row_combo(ui, "Orbit style", &mut m.orbit_style, &[OrbitStyle::Turntable, OrbitStyle::Trackball], |o| format!("{o:?}"), ch);
        row_drag(ui, "Orbit speed", &mut m.orbit_speed, 0.1..=5.0, 0.01, "x", ch);
        row_check(ui, "Invert orbit horizontally", &mut m.invert_orbit_x, ch);
        row_check(ui, "Invert orbit vertically", &mut m.invert_orbit_y, ch);
        row_check(ui, "Orbit around point under cursor", &mut m.orbit_around_cursor, ch);
        row_drag(ui, "Pan speed", &mut m.pan_speed, 0.1..=5.0, 0.01, "x", ch);
        row_drag(ui, "Zoom speed", &mut m.zoom_speed, 0.1..=5.0, 0.01, "x", ch);
        row_check(ui, "Invert wheel zoom direction", &mut m.invert_zoom, ch);
        row_check(ui, "Zoom towards cursor", &mut m.zoom_to_cursor, ch);
        row_drag(ui, "Pick tolerance", &mut m.pick_tolerance, 1.0..=20.0, 0.1, " px", ch);
        row_drag(ui, "View animation", &mut m.view_animation_ms, 0..=2000, 5.0, " ms", ch);
    });
    ui.label("The left button always selects.");
}
