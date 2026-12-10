//! Printer calibration for the 3D-print fit presets (gap per side, mm).
//!
//! Stored in the app settings (`Settings::fits`); the backend publishes the
//! current values every frame through [`set`] so the Fit dialog (which has
//! no settings access) can fill the gap when a preset is chosen.

use cad_parts::FitPreset;
use serde::{Deserialize, Serialize};
use std::sync::RwLock;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FitCalibration {
    pub press: f64,
    pub tight: f64,
    pub snug: f64,
    pub sliding: f64,
    pub loose: f64,
}

impl Default for FitCalibration {
    fn default() -> Self {
        let g = |p: FitPreset| p.default_gap().unwrap_or(0.0);
        FitCalibration { press: g(FitPreset::Press), tight: g(FitPreset::Tight), snug: g(FitPreset::Snug), sliding: g(FitPreset::Sliding), loose: g(FitPreset::Loose) }
    }
}

impl FitCalibration {
    /// Gap per side of a print preset (None for ISO fits).
    pub fn gap(&self, p: FitPreset) -> Option<f64> {
        Some(match p {
            FitPreset::Press => self.press,
            FitPreset::Tight => self.tight,
            FitPreset::Snug => self.snug,
            FitPreset::Sliding => self.sliding,
            FitPreset::Loose => self.loose,
            FitPreset::Custom => return FitPreset::Custom.default_gap(),
            FitPreset::Iso(_) => return None,
        })
    }

    fn fields(&mut self) -> [(&'static str, &mut f64); 5] {
        [("Press", &mut self.press), ("Tight", &mut self.tight), ("Snug", &mut self.snug), ("Sliding", &mut self.sliding), ("Loose", &mut self.loose)]
    }
}

static CURRENT: RwLock<Option<FitCalibration>> = RwLock::new(None);

/// Publish the settings' calibration.
pub fn set(c: &FitCalibration) {
    if let Ok(mut g) = CURRENT.write()
        && g.as_ref() != Some(c)
    {
        *g = Some(*c);
    }
}

/// Current calibration (defaults until the settings were published).
pub fn get() -> FitCalibration {
    CURRENT.read().ok().and_then(|g| *g).unwrap_or_default()
}

/// Settings rows: one gap per print preset. Returns true when changed.
pub fn settings_ui(ui: &mut egui::Ui, c: &mut FitCalibration) -> bool {
    let mut changed = false;
    ui.label(egui::RichText::new("3D-print fits (Fit feature)").strong());
    ui.label("Gap per side for each preset, from your printer's calibration prints (radial clearance for pins/holes, wall gap for slots).");
    egui::Grid::new("fit_calibration").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        for (label, v) in c.fields() {
            ui.label(label);
            changed |= ui.add(egui::DragValue::new(v).speed(0.005).range(-1.0..=2.0).max_decimals(3).suffix(" mm")).changed();
            ui.end_row();
        }
    });
    if ui.button("Reset fit gaps").clicked() {
        *c = FitCalibration::default();
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_publish() {
        let c = FitCalibration::default();
        assert_eq!(c.gap(FitPreset::Snug), Some(0.15));
        assert_eq!(c.gap(FitPreset::Iso(cad_parts::IsoFit::H7g6)), None);
        let mut custom = c;
        custom.snug = 0.18;
        set(&custom);
        assert_eq!(get().snug, 0.18);
        set(&c);
    }
}
