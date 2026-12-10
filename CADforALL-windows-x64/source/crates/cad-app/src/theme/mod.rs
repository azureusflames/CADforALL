//! Theme system: every colour the application uses lives in [`Theme`].

pub mod builtin;
pub mod color_util;
pub mod fields;
pub mod library;
pub mod visuals;

pub use library::ThemeLibrary;

use egui::Color32;
use serde::{Deserialize, Serialize};

/// UI chrome colours.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiColors {
    pub panel_bg: Color32,
    pub window_bg: Color32,
    pub extreme_bg: Color32,
    pub faint_bg: Color32,
    pub text: Color32,
    pub text_weak: Color32,
    pub accent: Color32,
    pub button_fill: Color32,
    pub button_hover: Color32,
    pub button_active: Color32,
    pub button_stroke: Color32,
    pub button_text: Color32,
    pub border: Color32,
    pub selection_bg: Color32,
    pub tab_active: Color32,
    pub tab_inactive: Color32,
    pub tooltip_bg: Color32,
    pub warning: Color32,
    pub error: Color32,
    pub success: Color32,
    pub info: Color32,
    pub hyperlink: Color32,
}

/// 3D viewport colours.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewportColors {
    pub bg_top: Color32,
    pub bg_bottom: Color32,
    pub face: Color32,
    pub edge: Color32,
    pub vertex: Color32,
    pub silhouette: Color32,
    pub selection: Color32,
    pub preselection: Color32,
    pub plane_fill: Color32,
    pub plane_border: Color32,
    pub grid_major: Color32,
    pub grid_minor: Color32,
    pub axis_x: Color32,
    pub axis_y: Color32,
    pub axis_z: Color32,
    pub view_cube_face: Color32,
    pub view_cube_text: Color32,
    pub view_cube_hover: Color32,
    /// Solid caps of the live section view.
    pub section_cap: Color32,
    /// Hatch lines and outlines on section caps.
    pub section_hatch: Color32,
}

/// Sketch colours.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SketchColors {
    pub under_constrained: Color32,
    pub fully_constrained: Color32,
    pub over_constrained: Color32,
    pub construction: Color32,
    pub dimension: Color32,
    pub point: Color32,
    pub region_fill: Color32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub name: String,
    /// Base egui palette (affects defaults of widgets not themed explicitly).
    pub dark: bool,
    pub corner_radius: f32,
    pub button_stroke_width: f32,
    pub ui: UiColors,
    pub viewport: ViewportColors,
    pub sketch: SketchColors,
}

impl Default for Theme {
    fn default() -> Self {
        builtin::dark()
    }
}
impl Default for UiColors {
    fn default() -> Self {
        builtin::dark().ui
    }
}
impl Default for ViewportColors {
    fn default() -> Self {
        builtin::dark().viewport
    }
}
impl Default for SketchColors {
    fn default() -> Self {
        builtin::dark().sketch
    }
}

impl Theme {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(s: &str) -> Result<Self, String> {
        serde_json::from_str(s).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_roundtrip() {
        let t = builtin::light();
        let back = Theme::from_json(&t.to_json()).unwrap();
        assert_eq!(t, back);
    }

    #[test]
    fn partial_json_fills_defaults() {
        let t = Theme::from_json(r#"{"name":"Mine"}"#).unwrap();
        assert_eq!(t.name, "Mine");
        assert_eq!(t.ui, builtin::dark().ui);
    }
}
