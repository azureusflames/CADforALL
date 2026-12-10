//! Output fineness (ADR-025).
//!
//! * [`ModelResolution`] — part of the [`crate::Document`]: the tolerances
//!   regeneration builds every solid with (display, booleans, measuring).
//!   Stored in the document so regeneration is deterministic.
//! * [`ExportQuality`] — chosen per export (default from the user's
//!   settings): mesh exports (STL/OBJ/3MF/glTF) regenerate the part studio
//!   at this resolution on a copy of the document (see
//!   [`crate::regen::regenerate_at`]); the user's document and undo history
//!   are not touched.

use cad_kernel::Resolution;
use serde::{Deserialize, Serialize};

/// Model resolution presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResolutionPreset {
    Coarse,
    /// The historical tolerances (size / 2000, ≥ 0.01 mm, 0.1 rad).
    Normal,
    Fine,
    Ultra,
    Custom,
}

impl ResolutionPreset {
    pub const ALL: [ResolutionPreset; 5] = [Self::Coarse, Self::Normal, Self::Fine, Self::Ultra, Self::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Self::Coarse => "Coarse",
            Self::Normal => "Normal",
            Self::Fine => "Fine",
            Self::Ultra => "Ultra",
            Self::Custom => "Custom",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Coarse => "fastest; visibly faceted (size/500, 14°)",
            Self::Normal => "classic (size/2000, at least 0.01 mm, 5.7°)",
            Self::Fine => "smooth on screen (≤ 0.01 mm, 3.4°)",
            Self::Ultra => "very smooth, slower booleans (≤ 0.002 mm, 1.7°)",
            Self::Custom => "your chord / angle tolerance",
        }
    }

    /// Parse a preset name (case-insensitive).
    pub fn parse(s: &str) -> Option<ResolutionPreset> {
        Self::ALL.into_iter().find(|p| p.label().eq_ignore_ascii_case(s.trim()))
    }
}

/// The document's build resolution.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelResolution {
    pub preset: ResolutionPreset,
    /// Custom chord tolerance (mm), used when `preset == Custom`.
    pub chord_mm: f64,
    /// Custom angle tolerance (degrees), used when `preset == Custom`.
    pub angle_deg: f64,
}

impl Default for ModelResolution {
    /// Files written before ADR-025 have no resolution and load as Normal
    /// (the behaviour they were made with).
    fn default() -> Self {
        ModelResolution { preset: ResolutionPreset::Normal, chord_mm: 0.01, angle_deg: 5.0 }
    }
}

impl ModelResolution {
    /// Resolution of newly created documents.
    pub fn new_document_default() -> Self {
        ModelResolution { preset: ResolutionPreset::Fine, ..Default::default() }
    }

    pub fn preset(p: ResolutionPreset) -> Self {
        ModelResolution { preset: p, ..Default::default() }
    }

    pub fn custom(chord_mm: f64, angle_deg: f64) -> Self {
        ModelResolution { preset: ResolutionPreset::Custom, chord_mm, angle_deg }
    }

    /// Kernel tolerances.
    pub fn to_kernel(&self) -> Resolution {
        match self.preset {
            ResolutionPreset::Coarse => Resolution::COARSE,
            ResolutionPreset::Normal => Resolution::NORMAL,
            ResolutionPreset::Fine => Resolution::FINE,
            ResolutionPreset::Ultra => Resolution::ULTRA,
            ResolutionPreset::Custom => Resolution::absolute(self.chord_mm, self.angle_deg.to_radians()),
        }
    }

    /// Short human-readable summary, e.g. "Fine (≤ 0.01 mm, 3.4°)".
    pub fn summary(&self) -> String {
        match self.preset {
            ResolutionPreset::Custom => format!("Custom ({} mm, {}°)", self.chord_mm, self.angle_deg),
            p => format!("{} — {}", p.label(), p.description()),
        }
    }
}

/// Export quality presets for mesh formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportPreset {
    /// Write the model meshes as they are (no regeneration).
    Model,
    Draft,
    Standard,
    /// Default: deviation well below a 0.01 mm printer resolution.
    PrintFine,
    PrintUltra,
    Custom,
}

impl ExportPreset {
    pub const ALL: [ExportPreset; 6] = [Self::Model, Self::Draft, Self::Standard, Self::PrintFine, Self::PrintUltra, Self::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Self::Model => "Same as model",
            Self::Draft => "Draft",
            Self::Standard => "Standard",
            Self::PrintFine => "Print (fine)",
            Self::PrintUltra => "Print (ultra)",
            Self::Custom => "Custom",
        }
    }

    /// Short key used by automation (`quality`).
    pub fn key(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Draft => "draft",
            Self::Standard => "standard",
            Self::PrintFine => "fine",
            Self::PrintUltra => "ultra",
            Self::Custom => "custom",
        }
    }

    /// (chord mm, angle degrees) of the fixed presets.
    pub fn tolerances(self) -> Option<(f64, f64)> {
        match self {
            Self::Draft => Some((0.02, 15.0)),
            Self::Standard => Some((0.01, 15.0)),
            Self::PrintFine => Some((0.003, 15.0)),
            Self::PrintUltra => Some((0.001, 15.0)),
            Self::Model | Self::Custom => None,
        }
    }

    pub fn parse(s: &str) -> Option<ExportPreset> {
        let t = s.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|p| p.key() == t || p.label().eq_ignore_ascii_case(&t)).or(match t.as_str() {
            "print" | "print_fine" | "printfine" => Some(Self::PrintFine),
            "print_ultra" | "printultra" => Some(Self::PrintUltra),
            "same" | "as_model" => Some(Self::Model),
            _ => None,
        })
    }
}

/// Smallest custom export chord tolerance (mm).
pub const MIN_EXPORT_CHORD_MM: f64 = cad_kernel::resolution::MIN_CHORD_TOL;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportQuality {
    pub preset: ExportPreset,
    /// Custom chord tolerance (mm, ≥ 0.0005).
    pub chord_mm: f64,
    /// Custom angle tolerance (degrees).
    pub angle_deg: f64,
}

impl Default for ExportQuality {
    fn default() -> Self {
        ExportQuality { preset: ExportPreset::PrintFine, chord_mm: 0.003, angle_deg: 15.0 }
    }
}

impl ExportQuality {
    pub fn preset(p: ExportPreset) -> Self {
        ExportQuality { preset: p, ..Default::default() }
    }

    pub fn custom(chord_mm: f64, angle_deg: f64) -> Self {
        ExportQuality { preset: ExportPreset::Custom, chord_mm, angle_deg }
    }

    /// Effective (chord mm, angle deg), None for "same as model".
    pub fn tolerances(&self) -> Option<(f64, f64)> {
        match self.preset {
            ExportPreset::Model => None,
            ExportPreset::Custom => Some((self.chord_mm.max(MIN_EXPORT_CHORD_MM), self.angle_deg.clamp(0.5, 45.0))),
            p => p.tolerances(),
        }
    }

    /// Kernel resolution to regenerate with (None = use the model as is).
    pub fn to_kernel(&self) -> Option<Resolution> {
        self.tolerances().map(|(c, a)| Resolution::absolute(c, a.to_radians()))
    }

    pub fn summary(&self) -> String {
        match self.tolerances() {
            None => self.preset.label().to_string(),
            Some((c, a)) => format!("{} ({} mm, {}°)", self.preset.label(), c, a),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_documents_load_as_normal() {
        let r: ModelResolution = serde_json::from_str("{}").unwrap();
        assert!(r.to_kernel().is_legacy());
        assert_eq!(ModelResolution::new_document_default().preset, ResolutionPreset::Fine);
    }

    #[test]
    fn export_presets() {
        assert_eq!(ExportQuality::default().tolerances(), Some((0.003, 15.0)));
        assert!(ExportQuality::preset(ExportPreset::Model).to_kernel().is_none());
        assert_eq!(ExportQuality::custom(0.0001, 10.0).tolerances().unwrap().0, MIN_EXPORT_CHORD_MM);
        assert_eq!(ExportPreset::parse("Print (fine)"), Some(ExportPreset::PrintFine));
        assert_eq!(ExportPreset::parse("ultra"), Some(ExportPreset::PrintUltra));
        assert_eq!(ResolutionPreset::parse("ultra"), Some(ResolutionPreset::Ultra));
        let c: Vec<f64> = [ExportPreset::Draft, ExportPreset::Standard, ExportPreset::PrintFine, ExportPreset::PrintUltra]
            .iter()
            .map(|p| p.tolerances().unwrap().0)
            .collect();
        assert!(c.windows(2).all(|w| w[0] > w[1]));
    }
}
