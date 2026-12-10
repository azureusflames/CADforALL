//! Font settings: bundled family choice, optional local font file, sizes per style.

use egui::{FontData, FontDefinitions, FontFamily};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Fonts bundled with egui.
pub const BUNDLED_FONTS: [&str; 2] = ["Ubuntu-Light", "Hack"];
const CUSTOM_FONT_KEY: &str = "user-font";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FontSettings {
    pub proportional: String,
    pub monospace: String,
    /// Optional path to a local .ttf/.otf file used as the primary UI font.
    pub custom_font_path: String,
    pub custom_for_monospace: bool,
    pub small_size: f32,
    pub body_size: f32,
    pub button_size: f32,
    pub heading_size: f32,
    pub monospace_size: f32,
}

impl Default for FontSettings {
    fn default() -> Self {
        Self {
            proportional: BUNDLED_FONTS[0].into(),
            monospace: BUNDLED_FONTS[1].into(),
            custom_font_path: String::new(),
            custom_for_monospace: false,
            small_size: 14.0,
            body_size: 15.0,
            button_size: 15.0,
            heading_size: 20.0,
            monospace_size: 14.0,
        }
    }
}

fn front(defs: &mut FontDefinitions, family: FontFamily, name: &str) {
    let list = defs.families.entry(family).or_default();
    list.retain(|n| n != name);
    list.insert(0, name.to_owned());
}

/// Build font definitions. Returns an error message if the custom font could not be loaded
/// (the bundled fonts are used in that case).
pub fn build_font_definitions(s: &FontSettings) -> (FontDefinitions, Option<String>) {
    let mut defs = FontDefinitions::default();
    let mut err = None;
    if defs.font_data.contains_key(&s.monospace) {
        front(&mut defs, FontFamily::Monospace, &s.monospace);
    }
    if defs.font_data.contains_key(&s.proportional) {
        front(&mut defs, FontFamily::Proportional, &s.proportional);
    }
    let path = s.custom_font_path.trim();
    if !path.is_empty() {
        match std::fs::read(path) {
            Ok(bytes) if looks_like_font(&bytes) => {
                defs.font_data.insert(CUSTOM_FONT_KEY.into(), Arc::new(FontData::from_owned(bytes)));
                front(&mut defs, FontFamily::Proportional, CUSTOM_FONT_KEY);
                if s.custom_for_monospace {
                    front(&mut defs, FontFamily::Monospace, CUSTOM_FONT_KEY);
                }
            }
            Ok(_) => err = Some(format!("'{path}' is not a TrueType/OpenType font")),
            Err(e) => err = Some(format!("Cannot read font '{path}': {e}")),
        }
    }
    (defs, err)
}

/// Cheap magic-number check so a wrong file does not crash the font loader.
fn looks_like_font(b: &[u8]) -> bool {
    matches!(b.get(0..4), Some([0, 1, 0, 0]) | Some(b"OTTO") | Some(b"true") | Some(b"ttcf"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_choice_goes_first() {
        let s = FontSettings { proportional: "Hack".into(), ..Default::default() };
        let (d, e) = build_font_definitions(&s);
        assert!(e.is_none());
        assert_eq!(d.families[&FontFamily::Proportional][0], "Hack");
    }

    #[test]
    fn missing_custom_font_reports_error() {
        let s = FontSettings { custom_font_path: "/definitely/not/here.ttf".into(), ..Default::default() };
        let (_, e) = build_font_definitions(&s);
        assert!(e.is_some());
    }
}
