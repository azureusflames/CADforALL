//! Geometric and dimensional constraints.

use serde::{Deserialize, Serialize};

/// Value of a dimensional constraint.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dimension {
    /// Unevaluated expression (e.g. `"#width / 2"`); evaluated by the model.
    pub expr: String,
    /// Internal value (mm or rad) used by the solver.
    pub value: f64,
    /// Reference (driven) dimension: not enforced, only measured.
    #[serde(default)]
    pub driven: bool,
    /// Text position chosen in the sketch editor (sketch coordinates); `None` = automatic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<cad_core::DVec2>,
}

/// Constraint kinds. Ids refer to sketch entities.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ConstraintKind {
    /// Two points coincide (point + curve behaves like `PointOnCurve`).
    Coincident { a: u64, b: u64 },
    /// Point lies on a line (infinite), circle, arc (its circle), ellipse or spline.
    PointOnCurve { point: u64, curve: u64 },
    Horizontal { line: u64 },
    Vertical { line: u64 },
    HorizontalPoints { a: u64, b: u64 },
    VerticalPoints { a: u64, b: u64 },
    Parallel { a: u64, b: u64 },
    Perpendicular { a: u64, b: u64 },
    /// Tangency: line–circle/arc/ellipse, circle/arc–circle/arc (`internal` selects
    /// internal tangency), and end-point (G1) tangency for splines.
    Tangent { a: u64, b: u64, #[serde(default)] internal: bool },
    /// Equal length (lines) or equal radius (circles/arcs).
    Equal { a: u64, b: u64 },
    Concentric { a: u64, b: u64 },
    Midpoint { point: u64, line: u64 },
    /// Points `a` and `b` are mirror images about line `axis`.
    Symmetric { a: u64, b: u64, axis: u64 },
    Collinear { a: u64, b: u64 },
    /// Lock all parameters of `entity` to `values` (see [`crate::Sketch::deep_params`]).
    Fix { entity: u64, values: Vec<f64> },
    /// Line normal to a curve (passes through circle/arc centre; perpendicular to a line).
    Normal { line: u64, curve: u64 },
    // ---- dimensional ----
    /// Point–point, point–line, line–line (parallel), point–circle, line–circle distance.
    Distance { a: u64, b: u64 },
    HorizontalDistance { a: u64, b: u64 },
    VerticalDistance { a: u64, b: u64 },
    /// Line length or arc length.
    Length { line: u64 },
    Radius { curve: u64 },
    Diameter { curve: u64 },
    /// Angle between two lines in [0, pi]; `supplementary` measures pi - angle.
    Angle { a: u64, b: u64, #[serde(default)] supplementary: bool },
}

impl ConstraintKind {
    /// Entity ids referenced directly by the constraint.
    pub fn refs(&self) -> Vec<u64> {
        use ConstraintKind::*;
        match self {
            Coincident { a, b }
            | HorizontalPoints { a, b }
            | VerticalPoints { a, b }
            | Parallel { a, b }
            | Perpendicular { a, b }
            | Tangent { a, b, .. }
            | Equal { a, b }
            | Concentric { a, b }
            | Collinear { a, b }
            | Distance { a, b }
            | HorizontalDistance { a, b }
            | VerticalDistance { a, b }
            | Angle { a, b, .. } => vec![*a, *b],
            PointOnCurve { point, curve } => vec![*point, *curve],
            Horizontal { line } | Vertical { line } | Length { line } => vec![*line],
            Midpoint { point, line } => vec![*point, *line],
            Symmetric { a, b, axis } => vec![*a, *b, *axis],
            Fix { entity, .. } => vec![*entity],
            Normal { line, curve } => vec![*line, *curve],
            Radius { curve } | Diameter { curve } => vec![*curve],
        }
    }

    /// Replace every reference to entity `from` by `to`.
    pub fn replace_ref(&mut self, from: u64, to: u64) {
        use ConstraintKind::*;
        let f = |v: &mut u64| {
            if *v == from {
                *v = to;
            }
        };
        match self {
            Coincident { a, b }
            | HorizontalPoints { a, b }
            | VerticalPoints { a, b }
            | Parallel { a, b }
            | Perpendicular { a, b }
            | Tangent { a, b, .. }
            | Equal { a, b }
            | Concentric { a, b }
            | Collinear { a, b }
            | Distance { a, b }
            | HorizontalDistance { a, b }
            | VerticalDistance { a, b }
            | Angle { a, b, .. } => {
                f(a);
                f(b);
            }
            PointOnCurve { point, curve } => {
                f(point);
                f(curve);
            }
            Horizontal { line } | Vertical { line } | Length { line } => f(line),
            Midpoint { point, line } => {
                f(point);
                f(line);
            }
            Symmetric { a, b, axis } => {
                f(a);
                f(b);
                f(axis);
            }
            Fix { entity, .. } => f(entity),
            Normal { line, curve } => {
                f(line);
                f(curve);
            }
            Radius { curve } | Diameter { curve } => f(curve),
        }
    }

    /// True for constraints carrying a [`Dimension`].
    pub fn is_dimensional(&self) -> bool {
        use ConstraintKind::*;
        matches!(
            self,
            Distance { .. } | HorizontalDistance { .. } | VerticalDistance { .. } | Length { .. } | Radius { .. } | Diameter { .. } | Angle { .. }
        )
    }

    /// True if the dimension value is an angle (radians).
    pub fn is_angular(&self) -> bool {
        matches!(self, ConstraintKind::Angle { .. })
    }
}

/// A constraint with its stable id and (for dimensional kinds) its dimension.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Constraint {
    pub id: u64,
    pub kind: ConstraintKind,
    #[serde(default)]
    pub dimension: Option<Dimension>,
}

impl Constraint {
    /// Is this a driven (reference) dimension?
    pub fn is_driven(&self) -> bool {
        self.dimension.as_ref().is_some_and(|d| d.driven)
    }
}
