//! Parameters of the `hole` command.

use super::args::{BodyRef, FeatureRef, Qty};
use serde::Deserialize;
use serde_json::Value;

/// `hole`: one Hole feature with one or more holes.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hole {
    /// Planar face selector the `points` lie on.
    #[serde(default)]
    pub face: Option<Value>,
    /// Points on `face`: [x, y] in the face frame (world X/Y on top faces)
    /// or [x, y, z] world points (projected). Default: the face centre.
    #[serde(default)]
    pub points: Option<Vec<Vec<f64>>>,
    /// Use the sketch's standalone points (else its circle centres).
    #[serde(default)]
    pub sketch: Option<FeatureRef>,
    /// simple | counterbore | countersink | counterdrill
    #[serde(default, rename = "type")]
    pub hole_type: Option<String>,
    /// clearance | tapped | custom (default clearance; custom needs `diameter`)
    #[serde(default)]
    pub purpose: Option<String>,
    /// Shorthand: true = purpose "tapped".
    #[serde(default)]
    pub tapped: bool,
    /// metric | metric_fine | unc | unf
    #[serde(default)]
    pub standard: Option<String>,
    #[serde(default)]
    pub size: Option<String>,
    /// close | normal | loose
    #[serde(default)]
    pub fit: Option<String>,
    /// socket_head | button_head | cheese_head | countersunk
    #[serde(default)]
    pub head: Option<String>,
    #[serde(default)]
    pub diameter: Option<Qty>,
    #[serde(default)]
    pub cbore_diameter: Option<Qty>,
    #[serde(default)]
    pub cbore_depth: Option<Qty>,
    #[serde(default)]
    pub csink_diameter: Option<Qty>,
    #[serde(default)]
    pub csink_angle: Option<Qty>,
    #[serde(default)]
    pub cdrill_diameter: Option<Qty>,
    #[serde(default)]
    pub cdrill_depth: Option<Qty>,
    #[serde(default)]
    pub cdrill_angle: Option<Qty>,
    /// through (default) | blind | up_to_next
    #[serde(default)]
    pub end: Option<String>,
    /// Blind depth (implies end = blind when `end` is omitted).
    #[serde(default)]
    pub depth: Option<Qty>,
    #[serde(default)]
    pub flat_bottom: bool,
    #[serde(default)]
    pub tip_angle: Option<Qty>,
    #[serde(default)]
    pub tap_depth: Option<Qty>,
    /// cosmetic (default) | modeled
    #[serde(default)]
    pub thread: Option<String>,
    #[serde(default)]
    pub flip: bool,
    #[serde(default)]
    pub targets: Option<Vec<BodyRef>>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}
