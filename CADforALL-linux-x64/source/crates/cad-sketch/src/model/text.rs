//! Text entity data (ADR-031): a string laid out with a font at an anchor point.

use cad_core::DVec2;
use cad_geom::Curve2;
pub use cad_text::{HAlign, TextLayout, VAlign};
use serde::{Deserialize, Serialize};

fn default_font() -> String {
    cad_text::BUILTIN_DEFAULT.to_string()
}

/// A text entity. Its glyph outlines are closed loops for region detection
/// (letters become regions, counters of "O"/"A"/"B" become holes).
///
/// Solver view: the anchor is an ordinary point entity (constrain it with
/// coincident / distance constraints); `rotation` is the text's own solver
/// parameter and the text acts like a direction line from the anchor along its
/// baseline, so Horizontal / Vertical / Parallel / Perpendicular / Angle work on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SketchText {
    /// Anchor point entity id.
    pub anchor: u64,
    pub text: String,
    /// Builtin family ("Liberation Sans" / "Liberation Serif" / "Liberation Mono")
    /// or an installed font file path.
    #[serde(default = "default_font")]
    pub font: String,
    /// Cap height in mm (value of `height_expr` after regeneration).
    pub height: f64,
    /// Optional expression driving `height` ("" = plain value).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub height_expr: String,
    /// Baseline direction, radians CCW from sketch +x.
    #[serde(default)]
    pub rotation: f64,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub halign: HAlign,
    #[serde(default)]
    pub valign: VAlign,
    /// Extra letter spacing in mm.
    #[serde(default)]
    pub spacing: f64,
}

impl SketchText {
    pub fn new(anchor: u64, text: impl Into<String>, height: f64) -> Self {
        SketchText {
            anchor,
            text: text.into(),
            font: default_font(),
            height,
            height_expr: String::new(),
            rotation: 0.0,
            bold: false,
            italic: false,
            halign: HAlign::Left,
            valign: VAlign::Baseline,
            spacing: 0.0,
        }
    }

    pub fn style(&self) -> cad_text::TextStyle {
        cad_text::TextStyle {
            font: self.font.clone(),
            height: self.height,
            bold: self.bold,
            italic: self.italic,
            halign: self.halign,
            valign: self.valign,
            spacing: self.spacing,
        }
    }

    /// Layout with the anchor at `at`.
    pub fn layout(&self, at: DVec2) -> Result<TextLayout, cad_text::TextError> {
        cad_text::layout_text(&self.text, &self.style(), at, self.rotation)
    }

    /// All glyph curves with the anchor at `at` (empty when the font fails).
    pub fn curves(&self, at: DVec2) -> Vec<Curve2> {
        self.layout(at).map(|l| l.curves().cloned().collect()).unwrap_or_default()
    }
}
