//! Parameters of sketch and feature commands.

use super::args::*;
use super::params_doc::yes;
use crate::sketch::spec::{ConstraintSpec, EntitySpec};
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateSketch {
    /// "Top" | "Front" | "Right" | face id | {"face": selector} | {"feature": plane} | {"offset": {"base": .., "distance": ..}}
    #[serde(default)]
    pub plane: Option<Value>,
    #[serde(default)]
    pub entities: Vec<EntitySpec>,
    #[serde(default)]
    pub constraints: Vec<ConstraintSpec>,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddSketchEntities {
    pub sketch: FeatureRef,
    pub entities: Vec<EntitySpec>,
    #[serde(default)]
    pub constraints: Vec<ConstraintSpec>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddSketchConstraint {
    pub sketch: FeatureRef,
    pub constraints: Vec<ConstraintSpec>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SketchArg {
    #[serde(default)]
    pub sketch: Option<FeatureRef>,
}

/// `extrude`: friendly extrude parameters (see `features::extrude`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extrude {
    #[serde(default)]
    pub sketch: Option<FeatureRef>,
    /// "auto" (default) | "all" | "text" | [region ids]
    #[serde(default)]
    pub regions: Option<Value>,
    /// Planar faces to extrude instead of sketch regions.
    #[serde(default)]
    pub faces: Option<Value>,
    #[serde(default)]
    pub depth: Option<Qty>,
    /// "new" | "add" | "remove" | "intersect"
    #[serde(default)]
    pub op: Option<String>,
    /// "auto" | "normal" | "reverse"
    #[serde(default)]
    pub direction: Option<String>,
    #[serde(default)]
    pub symmetric: bool,
    #[serde(default)]
    pub through_all: bool,
    #[serde(default)]
    pub up_to: Option<Value>,
    #[serde(default)]
    pub offset: Option<Qty>,
    #[serde(default)]
    pub second_depth: Option<Qty>,
    #[serde(default)]
    pub draft: Option<Qty>,
    #[serde(default)]
    pub targets: Option<Vec<BodyRef>>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revolve {
    #[serde(default)]
    pub sketch: Option<FeatureRef>,
    #[serde(default)]
    pub regions: Option<Value>,
    pub axis: Value,
    #[serde(default)]
    pub angle: Option<Qty>,
    #[serde(default)]
    pub symmetric: bool,
    #[serde(default)]
    pub reverse: bool,
    #[serde(default)]
    pub op: Option<String>,
    #[serde(default)]
    pub targets: Option<Vec<BodyRef>>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fillet {
    pub edges: Value,
    pub radius: Qty,
    #[serde(default)]
    pub tangent_propagation: Option<bool>,
    /// Variable radius: `[{"at": 0..1, "radius": qty}, ...]` along each chain.
    #[serde(default)]
    pub radius_points: Vec<super::params_face::RadiusPointArg>,
    #[serde(default)]
    pub smooth: bool,
    /// Corner setback factor (>= 1, default 1 = sphere corners).
    #[serde(default)]
    pub setback: Option<f64>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chamfer {
    pub edges: Value,
    pub distance: Qty,
    #[serde(default)]
    pub distance2: Option<Qty>,
    #[serde(default)]
    pub angle: Option<Qty>,
    #[serde(default)]
    pub tangent_propagation: Option<bool>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shell {
    #[serde(default)]
    pub faces: Option<Value>,
    #[serde(default)]
    pub body: Option<BodyRef>,
    pub thickness: Qty,
    #[serde(default)]
    pub outward: bool,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pattern {
    /// "linear" | "circular"
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub bodies: Option<Vec<BodyRef>>,
    #[serde(default)]
    pub direction: Option<Value>,
    #[serde(default)]
    pub axis: Option<Value>,
    pub count: Qty,
    #[serde(default)]
    pub spacing: Option<Qty>,
    #[serde(default)]
    pub angle: Option<Qty>,
    #[serde(default)]
    pub reverse: bool,
    #[serde(default)]
    pub second_direction: Option<Value>,
    #[serde(default)]
    pub second_count: Option<Qty>,
    #[serde(default)]
    pub second_spacing: Option<Qty>,
    #[serde(default = "yes")]
    pub merge: bool,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mirror {
    #[serde(default)]
    pub bodies: Option<Vec<BodyRef>>,
    pub plane: Value,
    #[serde(default = "yes")]
    pub merge: bool,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Primitive {
    /// "box" | "cylinder" | "sphere" | "cone" | "torus"
    pub shape: String,
    #[serde(default)]
    pub size: Option<[Qty; 3]>,
    #[serde(default)]
    pub radius: Option<Qty>,
    #[serde(default)]
    pub height: Option<Qty>,
    #[serde(default)]
    pub r1: Option<Qty>,
    #[serde(default)]
    pub r2: Option<Qty>,
    #[serde(default)]
    pub major: Option<Qty>,
    #[serde(default)]
    pub minor: Option<Qty>,
    #[serde(default)]
    pub plane: Option<Value>,
    /// Base point [x, y, z] (document units); only with Top/Front/Right planes.
    #[serde(default)]
    pub position: Option<P3>,
    #[serde(default)]
    pub op: Option<String>,
    #[serde(default)]
    pub targets: Option<Vec<BodyRef>>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boolean {
    /// "add" | "remove" | "intersect"
    pub op: String,
    pub targets: Vec<BodyRef>,
    pub tools: Vec<BodyRef>,
    #[serde(default)]
    pub keep_tools: bool,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}
