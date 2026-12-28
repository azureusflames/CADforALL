//! Sketch entities (points and curves).

use cad_core::DVec2;
use super::text::SketchText;
use serde::{Deserialize, Serialize};

/// How the defining points of a spline are interpreted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SplineKind {
    /// The curve passes through every point (global interpolation).
    #[default]
    Interpolating,
    /// The points are B-spline control points (clamped, uniform knots).
    ControlPoints,
}

/// Geometry of an entity. Curves reference point entities by id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Geometry {
    Point { pos: DVec2 },
    Line { p1: u64, p2: u64 },
    Circle { center: u64, radius: f64 },
    /// Circular arc from `start` to `end` around `center` (counter-clockwise if `ccw`).
    /// The solver keeps `|start-center| == |end-center|` implicitly.
    Arc { center: u64, start: u64, end: u64, ccw: bool },
    /// Full ellipse: `major` is the end point of the major semi-axis.
    Ellipse { center: u64, major: u64, minor_radius: f64 },
    Spline { points: Vec<u64>, kind: SplineKind, degree: usize },
    /// Text laid out at an anchor point (ADR-031); many curves, see [`SketchText`].
    Text(SketchText),
}

impl Geometry {
    /// Visit every point entity id referenced by this geometry (in stable order).
    pub fn visit_point_refs(&self, mut f: impl FnMut(u64)) {
        match self {
            Geometry::Point { .. } => {}
            Geometry::Line { p1, p2 } => {
                f(*p1);
                f(*p2);
            }
            Geometry::Circle { center, .. } => f(*center),
            Geometry::Arc { center, start, end, .. } => {
                f(*center);
                f(*start);
                f(*end);
            }
            Geometry::Ellipse { center, major, .. } => {
                f(*center);
                f(*major);
            }
            Geometry::Spline { points, .. } => points.iter().copied().for_each(f),
            Geometry::Text(t) => f(t.anchor),
        }
    }

    /// Mutably visit every point entity id referenced by this geometry.
    pub fn visit_point_refs_mut(&mut self, mut f: impl FnMut(&mut u64)) {
        match self {
            Geometry::Point { .. } => {}
            Geometry::Line { p1, p2 } => {
                f(p1);
                f(p2);
            }
            Geometry::Circle { center, .. } => f(center),
            Geometry::Arc { center, start, end, .. } => {
                f(center);
                f(start);
                f(end);
            }
            Geometry::Ellipse { center, major, .. } => {
                f(center);
                f(major);
            }
            Geometry::Spline { points, .. } => points.iter_mut().for_each(f),
            Geometry::Text(t) => f(&mut t.anchor),
        }
    }

    /// Point entities this geometry references (in a stable order).
    pub fn point_refs(&self) -> Vec<u64> {
        let mut out = Vec::new();
        self.visit_point_refs(|id| out.push(id));
        out
    }

    /// End points of an open curve (none for points / closed curves).
    pub fn endpoints(&self) -> Option<(u64, u64)> {
        match self {
            Geometry::Line { p1, p2 } => Some((*p1, *p2)),
            Geometry::Arc { start, end, .. } => Some((*start, *end)),
            Geometry::Spline { points, .. } if points.len() >= 2 && points[0] != points[points.len() - 1] => {
                Some((points[0], points[points.len() - 1]))
            }
            _ => None,
        }
    }

    /// Replace every referenced point id `from` by `to`.
    pub fn replace_point(&mut self, from: u64, to: u64) {
        self.visit_point_refs_mut(|v| {
            if *v == from {
                *v = to;
            }
        });
    }

    pub fn is_point(&self) -> bool {
        matches!(self, Geometry::Point { .. })
    }
    pub fn is_line(&self) -> bool {
        matches!(self, Geometry::Line { .. })
    }
    /// Circle or arc.
    pub fn is_circular(&self) -> bool {
        matches!(self, Geometry::Circle { .. } | Geometry::Arc { .. })
    }
    pub fn is_text(&self) -> bool {
        matches!(self, Geometry::Text(_))
    }
    pub fn as_text(&self) -> Option<&SketchText> {
        match self {
            Geometry::Text(t) => Some(t),
            _ => None,
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Geometry::Point { .. } => "point",
            Geometry::Line { .. } => "line",
            Geometry::Circle { .. } => "circle",
            Geometry::Arc { .. } => "arc",
            Geometry::Ellipse { .. } => "ellipse",
            Geometry::Spline { .. } => "spline",
            Geometry::Text(_) => "text",
        }
    }
}

/// A sketch entity with its flags.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub id: u64,
    pub geom: Geometry,
    /// Construction geometry: constrained like any other but ignored by region detection.
    #[serde(default)]
    pub construction: bool,
    /// External reference (geometry projected from the 3D model): the solver treats
    /// it — and the points it references — as fixed.
    #[serde(default)]
    pub external: bool,
}
