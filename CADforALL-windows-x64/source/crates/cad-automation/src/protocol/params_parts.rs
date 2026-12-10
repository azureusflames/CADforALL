//! Parameters of `list_standard_parts`, `insert_standard_part` and `fit`.

use super::args::*;
use serde::Deserialize;
use serde_json::Value;

/// `list_standard_parts`: the catalog, one part's sizes, or one size's
/// lengths and key dimensions.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListStandardParts {
    #[serde(default)]
    pub part: Option<String>,
    #[serde(default)]
    pub size: Option<String>,
}

/// `insert_standard_part`: into the active part studio (a new feature) or,
/// with `assembly`, as an instance with a mate connector.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InsertStandardPart {
    pub part: String,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub length: Option<Qty>,
    /// cosmetic (default) | modeled
    #[serde(default)]
    pub thread: Option<String>,
    #[serde(default)]
    pub detailed: bool,
    #[serde(default)]
    pub plane: Option<Value>,
    /// Cylindrical face selector: centre the part on that hole / shaft.
    #[serde(default)]
    pub hole: Option<Value>,
    #[serde(default)]
    pub position: Option<[Qty; 2]>,
    #[serde(default)]
    pub offset: Option<Qty>,
    #[serde(default)]
    pub rotation: Option<Qty>,
    #[serde(default)]
    pub flip: bool,
    #[serde(default)]
    pub op: Option<String>,
    #[serde(default)]
    pub targets: Option<Vec<BodyRef>>,
    /// Assembly name or id: insert there instead of the part studio.
    #[serde(default)]
    pub assembly: Option<Value>,
    /// Assembly only: instance position [x, y, z].
    #[serde(default)]
    pub at: Option<[f64; 3]>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

/// `fit`: offset mating faces by a fit preset.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fit {
    /// Faces of the hole / bore / slot side.
    #[serde(default)]
    pub hole: Option<Value>,
    /// Faces of the pin / shaft / tab side.
    #[serde(default)]
    pub shaft: Option<Value>,
    /// press | tight | snug (default) | sliding | loose | custom | H7/g6 | H7/h6 | H7/p6 | H11/c11
    #[serde(default)]
    pub preset: Option<String>,
    /// Gap per side (print presets / custom); default = the preset's value.
    #[serde(default)]
    pub gap: Option<Qty>,
    /// hole (default) | shaft | split
    #[serde(default)]
    pub side: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}
