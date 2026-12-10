//! General, Units and Performance pages.

use super::widgets::*;
use super::Changes;
use crate::settings::general::{DisplayBackend, StartupBehavior};
use crate::settings::units::angle_suffix;
use crate::settings::Settings;
use cad_core::{AngleUnit, LengthUnit};

pub fn general(ui: &mut egui::Ui, s: &mut Settings, ch: &mut Changes) {
    let g = &mut s.general;
    grid(ui, "general", |ui| {
        row_combo(ui, "On startup", &mut g.startup, &StartupBehavior::ALL, |v| v.label().into(), ch);
        row_drag(ui, "Autosave interval (0 = off)", &mut g.autosave_minutes, 0..=120, 0.2, " min", ch);
        row_drag(ui, "Undo depth", &mut g.undo_depth, 10..=10000, 1.0, " steps", ch);
        row_drag(ui, "Recent files to remember", &mut g.recent_files_count, 0..=50, 0.2, "", ch);
        row_check(ui, "Confirm before closing", &mut g.confirm_on_close, ch);
        row_check(ui, "Show tooltips", &mut g.show_tooltips, ch);
        row_drag(ui, "Notification duration", &mut g.toast_seconds, 1.0..=30.0, 0.1, " s", ch);
        row_combo(ui, "Lock panes in place", &mut g.lock_panes, &[false, true], |l| lock_text(l).into(), ch);
        if cfg!(target_os = "linux") {
            row_combo(ui, "Display backend (restart)", &mut g.display_backend, &DisplayBackend::ALL, |b| b.label().into(), ch);
        }
        ch.any |= crate::automation::settings_rows(ui, g);
    });
}

/// "Locked" / "Unlocked" (shared with the View menu).
pub fn lock_text(locked: bool) -> &'static str {
    if locked { "Locked" } else { "Unlocked" }
}

pub fn units(ui: &mut egui::Ui, s: &mut Settings, ch: &mut Changes) {
    let u = &mut s.units;
    grid(ui, "units", |ui| {
        row_combo(ui, "Length", &mut u.length, &LengthUnit::ALL, |l| l.suffix().into(), ch);
        row_combo(ui, "Angle", &mut u.angle, &[AngleUnit::Degree, AngleUnit::Radian], |a| angle_suffix(a).into(), ch);
        row_drag(ui, "Length decimals", &mut u.length_decimals, 0..=8, 0.1, "", ch);
        row_drag(ui, "Angle decimals", &mut u.angle_decimals, 0..=8, 0.1, "", ch);
    });
    ui.add_space(8.0);
    ui.label(format!("Example: {}  /  {}", u.fmt_length(12.3456789), u.fmt_angle(0.5)));
}

pub fn performance(ui: &mut egui::Ui, s: &mut Settings, ch: &mut Changes) {
    ui.label(egui::RichText::new("Mesh export (STL, OBJ, 3MF, glTF)").strong());
    if crate::backend::model::export_ui::quality_editor(ui, &mut s.export.default_quality, "settings_export_quality") {
        ch.any = true;
    }
    if let Some((c, a)) = s.export.default_quality.tolerances() {
        ui.label(format!("Default: surfaces deviate at most {c} mm from the exact model (facets ≤ {a}°). The export dialog lets you change it per export."));
    } else {
        ui.label("Default: export the model meshes as they are (model resolution).");
    }
    ui.add_space(10.0);
    ui.label(egui::RichText::new("Model resolution").strong());
    ui.label("How finely solids are built for display, booleans and measuring is stored in each document: Tools → Model resolution….");
    ui.add_space(10.0);
    grid(ui, "perf", |ui| {
        row_combo(ui, "Anti-aliasing (MSAA)", &mut s.viewport.msaa, &[1, 2, 4, 8], |m| if m == 1 { "Off".into() } else { format!("{m}x") }, ch);
    });
    ui.label("MSAA is clamped to what the GPU supports.");
    ui.add_space(10.0);
    if crate::parts_ui::calibration::settings_ui(ui, &mut s.fits) {
        ch.any = true;
    }
}
