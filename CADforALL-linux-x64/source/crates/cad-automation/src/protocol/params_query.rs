//! Parameters of query, file, render and meta commands.

use super::args::*;
use super::params_doc::yes;
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListGeom {
    #[serde(default)]
    pub body: Option<BodyRef>,
    /// Optional selector to filter.
    #[serde(default)]
    pub select: Option<Value>,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectArgs {
    #[serde(default)]
    pub faces: Option<Value>,
    #[serde(default)]
    pub edges: Option<Value>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measure {
    pub a: Value,
    #[serde(default)]
    pub b: Option<Value>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MassArgs {
    #[serde(default)]
    pub bodies: Option<Vec<BodyRef>>,
    /// g/cm³ (default 1.0; steel 7.85, aluminium 2.70, PLA 1.24).
    #[serde(default)]
    pub density: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodiesArg {
    #[serde(default)]
    pub bodies: Option<Vec<BodyRef>>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Export {
    pub path: String,
    #[serde(default)]
    pub bodies: Option<Vec<BodyRef>>,
    /// For .dxf/.svg: export this sketch instead of a drawing of the bodies.
    #[serde(default)]
    pub sketch: Option<FeatureRef>,
    /// For .pdf/.dxf/.svg drawings: name of an existing drawing tab.
    #[serde(default)]
    pub drawing: Option<String>,
    /// Mesh formats: export quality preset ("model", "draft", "standard",
    /// "fine" = Print (fine) default, "ultra", "custom").
    #[serde(default)]
    pub quality: Option<String>,
    /// Mesh formats: custom chord tolerance in mm (implies "custom").
    #[serde(default)]
    pub chord_tol: Option<f64>,
    /// Mesh formats: custom angle tolerance in degrees (implies "custom").
    #[serde(default)]
    pub angle_tol: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Import {
    pub path: String,
    /// DXF only: plane of the created sketch (default Top).
    #[serde(default)]
    pub plane: Option<Value>,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderView {
    /// "iso" (default) | "front" | "back" | "top" | "bottom" | "left" | "right" | "dimetric" | [dx,dy,dz]
    #[serde(default)]
    pub view: Option<Value>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    /// Write the PNG here. Without a path the PNG is returned as base64.
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default = "yes")]
    pub edges: bool,
    #[serde(default)]
    pub sketches: bool,
    /// Faces/edges to draw in orange: {"faces": selector, "edges": selector}
    #[serde(default)]
    pub highlight: Option<Value>,
    /// Also include base64 PNG when `path` is given.
    #[serde(default)]
    pub return_base64: bool,
    /// Live section view: "Front" | {"plane", "offset", "flip", "normal", "origin"} | {"planes": [..], "mode"}.
    #[serde(default)]
    pub section: Option<Value>,
    /// Print-check colours: "overhang" | "thickness" | {"type", "build_direction", "overhang_angle", "min_wall"}.
    #[serde(default)]
    pub overlay: Option<Value>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DescribeSchema {
    #[serde(default)]
    pub command: Option<String>,
    /// Return full schemas of every command.
    #[serde(default)]
    pub all: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub commands: Vec<Value>,
    #[serde(default = "yes")]
    pub stop_on_error: bool,
}
