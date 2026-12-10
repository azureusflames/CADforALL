//! Text style parameters shared with the sketch entity.

use serde::{Deserialize, Serialize};

/// Horizontal alignment of each line relative to the anchor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Vertical alignment of the text block relative to the anchor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VAlign {
    /// Anchor on the baseline of the first line.
    #[default]
    Baseline,
    /// Anchor at half the cap height of the block (centre of capitals).
    Middle,
    /// Anchor at the cap line of the first line.
    Top,
}

impl HAlign {
    pub const ALL: [HAlign; 3] = [HAlign::Left, HAlign::Center, HAlign::Right];
    pub fn label(self) -> &'static str {
        match self {
            HAlign::Left => "Left",
            HAlign::Center => "Center",
            HAlign::Right => "Right",
        }
    }
}

impl VAlign {
    pub const ALL: [VAlign; 3] = [VAlign::Baseline, VAlign::Middle, VAlign::Top];
    pub fn label(self) -> &'static str {
        match self {
            VAlign::Baseline => "Baseline",
            VAlign::Middle => "Middle",
            VAlign::Top => "Top",
        }
    }
}

/// Everything that shapes text except its position and rotation.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// Builtin family name ("Liberation Sans", "Liberation Serif", "Liberation Mono")
    /// or the path of an installed `.ttf` / `.otf` file.
    pub font: String,
    /// Cap height in mm.
    pub height: f64,
    pub bold: bool,
    pub italic: bool,
    pub halign: HAlign,
    pub valign: VAlign,
    /// Extra space between letters in mm (may be negative).
    pub spacing: f64,
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle {
            font: crate::BUILTIN_DEFAULT.into(),
            height: 5.0,
            bold: false,
            italic: false,
            halign: HAlign::Left,
            valign: VAlign::Baseline,
            spacing: 0.0,
        }
    }
}
