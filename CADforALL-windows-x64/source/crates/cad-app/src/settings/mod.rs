//! All user-changeable settings, persisted as `settings.json` in the config dir.

pub mod fonts;
pub mod general;
pub mod storage;
pub mod units;
pub mod viewport;

use crate::input::{KeyMap, MouseSettings};
use crate::theme::ThemeLibrary;
use serde::{Deserialize, Serialize};

pub const SETTINGS_FILE: &str = "settings.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSettings {
    /// Global UI zoom (1.0 = native).
    pub scale: f32,
    pub fonts: fonts::FontSettings,
    pub toolbar_labels: bool,
    pub toolbar_icon_size: f32,
    /// Maximum toolbar rows (1-3); buttons wrap onto another row only when the
    /// window is too narrow, and the last row scrolls if they still don't fit.
    pub toolbar_rows: u8,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self { scale: 1.0, fonts: Default::default(), toolbar_labels: true, toolbar_icon_size: 24.0, toolbar_rows: 2 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub general: general::GeneralSettings,
    pub ui: UiSettings,
    pub themes: ThemeLibrary,
    pub units: units::UnitSettings,
    pub viewport: viewport::ViewportSettings,
    pub mouse: MouseSettings,
    pub keymap: KeyMap,
    /// Mesh export defaults. Replaces the former display tessellation
    /// settings, which had no effect (meshes are built at the document's
    /// model resolution).
    pub export: general::ExportSettings,
    /// "Analyze for printing" settings (build direction, overhang limit, min wall, bed…).
    pub print: cad_inspect::print::PrintSettings,
    /// Printer calibration of the 3D-print fit presets (gap per side).
    pub fits: crate::parts_ui::calibration::FitCalibration,
}

impl Settings {
    /// Load from the config dir; falls back to defaults (and reports why).
    pub fn load() -> (Self, Option<String>) {
        let Some(path) = storage::config_file(SETTINGS_FILE) else {
            return (Self::default(), Some("No config directory available".into()));
        };
        if !path.exists() {
            return (Self::default(), None);
        }
        match storage::load_json(&path) {
            Ok(s) => (s, None),
            Err(e) => (Self::default(), Some(format!("Settings reset to defaults: {e}"))),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = storage::config_file(SETTINGS_FILE).ok_or("No config directory available")?;
        storage::save_json(&path, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_json_roundtrip() {
        let mut s = Settings::default();
        s.ui.scale = 1.25;
        s.viewport.msaa = 8;
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn empty_json_gives_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Settings::default());
    }
}
