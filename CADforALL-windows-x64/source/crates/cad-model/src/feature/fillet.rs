use crate::expr::Expr;
use crate::refs::EdgeRef;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FilletFeature {
    pub edges: Vec<EdgeRef>,
    pub radius: Expr,
    #[serde(default = "yes")]
    pub tangent_propagation: bool,
    /// Variable radius: `(u, radius)` with `u` in 0..1 along each tangent
    /// chain. Empty = constant `radius`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub radius_points: Vec<RadiusPoint>,
    /// Smooth (cubic ease) instead of linear radius transitions.
    #[serde(default, skip_serializing_if = "is_false")]
    pub smooth: bool,
    /// Corner setback factor (>= 1; 1 = sphere corners for equal radii).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub setback: f64,
}

/// One control point of a variable-radius fillet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadiusPoint {
    /// Position along the chain, 0 = start, 1 = end.
    pub u: f64,
    pub radius: Expr,
}

impl FilletFeature {
    /// Constant-radius fillet with tangent propagation.
    pub fn new(edges: Vec<EdgeRef>, radius: Expr) -> Self {
        FilletFeature { edges, radius, tangent_propagation: true, radius_points: Vec::new(), smooth: false, setback: 1.0 }
    }
}

fn yes() -> bool {
    true
}
fn one() -> f64 {
    1.0
}
fn is_one(x: &f64) -> bool {
    *x == 1.0
}
fn is_false(b: &bool) -> bool {
    !*b
}
