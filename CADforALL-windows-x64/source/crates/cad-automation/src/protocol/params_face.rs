//! Parameters of the direct face-edit commands.

use super::args::Qty;
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OffsetFace {
    pub faces: Value,
    pub distance: Qty,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveFace {
    pub faces: Value,
    #[serde(default)]
    pub translate: Option<[Qty; 3]>,
    #[serde(default)]
    pub axis: Option<Value>,
    #[serde(default)]
    pub angle: Option<Qty>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteFace {
    pub faces: Value,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplaceFace {
    pub faces: Value,
    pub target: Value,
    #[serde(default)]
    pub offset: Option<Qty>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub faces: Value,
    #[serde(default)]
    pub neutral: Option<Value>,
    pub angle: Qty,
    #[serde(default)]
    pub flip: bool,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

/// One `radius_points` entry of `fillet`: `{"at": 0..1, "radius": qty}`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadiusPointArg {
    pub at: f64,
    pub radius: Qty,
}
