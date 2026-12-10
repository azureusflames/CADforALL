//! Parameters of document, history and variable commands.

#![allow(unused_imports)]
use super::args::*;
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Empty {}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewDocument {
    #[serde(default)]
    pub name: Option<String>,
    /// "mm" | "cm" | "m" | "in" | "ft"
    #[serde(default)]
    pub units: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathArg {
    pub path: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveArgs {
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetUnits {
    #[serde(default)]
    pub length: Option<String>,
    /// "deg" | "rad"
    #[serde(default)]
    pub angle: Option<String>,
}

/// `set_resolution`: the document's model resolution.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetResolution {
    /// "coarse" | "normal" | "fine" | "ultra" | "custom"
    #[serde(default)]
    pub preset: Option<String>,
    /// Custom chord tolerance in mm (implies "custom").
    #[serde(default)]
    pub chord_tol: Option<f64>,
    /// Custom angle tolerance in degrees (implies "custom").
    #[serde(default)]
    pub angle_tol: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudioArg {
    /// Studio id or name.
    pub studio: FeatureRef,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureArg {
    pub feature: FeatureRef,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddFeature {
    /// A cad_model FeatureKind as JSON, e.g. {"Extrude": {...}}.
    pub definition: Value,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateFeature {
    pub feature: FeatureRef,
    #[serde(default)]
    pub definition: Option<Value>,
    /// RFC 7386 JSON merge patch applied to the current definition.
    #[serde(default)]
    pub patch: Option<Value>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteFeature {
    pub feature: FeatureRef,
    #[serde(default)]
    pub with_dependents: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameFeature {
    pub feature: FeatureRef,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suppress {
    pub feature: FeatureRef,
    #[serde(default = "yes")]
    pub suppressed: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetRollback {
    /// Number of active features (null/absent = all).
    #[serde(default)]
    pub index: Option<usize>,
    /// Alternative: place the bar right after this feature.
    #[serde(default)]
    pub after: Option<FeatureRef>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveFeature {
    pub feature: FeatureRef,
    pub index: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetVariable {
    pub name: String,
    pub value: Qty,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameArg {
    pub name: String,
}

pub(super) fn yes() -> bool {
    true
}
