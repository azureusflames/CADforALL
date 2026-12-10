//! Human-readable names and icons of entities and constraints.

use crate::icons::Icon;
use cad_sketch::{Constraint, ConstraintKind, Sketch};

/// "line 12", "point 3"…
pub fn entity_label(sk: &Sketch, id: u64) -> String {
    match sk.geometry(id) {
        Some(g) => format!("{} {id}", g.name()),
        None => format!("#{id}"),
    }
}

/// Short name of a constraint kind.
pub fn kind_name(k: &ConstraintKind) -> &'static str {
    use ConstraintKind::*;
    match k {
        Coincident { .. } => "Coincident",
        PointOnCurve { .. } => "Point on curve",
        Horizontal { .. } | HorizontalPoints { .. } => "Horizontal",
        Vertical { .. } | VerticalPoints { .. } => "Vertical",
        Parallel { .. } => "Parallel",
        Perpendicular { .. } => "Perpendicular",
        Tangent { .. } => "Tangent",
        Equal { .. } => "Equal",
        Concentric { .. } => "Concentric",
        Midpoint { .. } => "Midpoint",
        Symmetric { .. } => "Symmetric",
        Collinear { .. } => "Collinear",
        Fix { .. } => "Fix",
        Normal { .. } => "Normal",
        Distance { .. } => "Distance",
        HorizontalDistance { .. } => "Horizontal distance",
        VerticalDistance { .. } => "Vertical distance",
        Length { .. } => "Length",
        Radius { .. } => "Radius",
        Diameter { .. } => "Diameter",
        Angle { .. } => "Angle",
    }
}

/// Glyph icon of a geometric constraint.
pub fn kind_icon(k: &ConstraintKind) -> Icon {
    use ConstraintKind::*;
    match k {
        Coincident { .. } | PointOnCurve { .. } => Icon::Coincident,
        Horizontal { .. } | HorizontalPoints { .. } => Icon::Horizontal,
        Vertical { .. } | VerticalPoints { .. } => Icon::Vertical,
        Parallel { .. } | Collinear { .. } => Icon::Parallel,
        Perpendicular { .. } | Normal { .. } => Icon::Perpendicular,
        Tangent { .. } => Icon::Tangent,
        Equal { .. } => Icon::Equal,
        Concentric { .. } => Icon::Concentric,
        Midpoint { .. } => Icon::Midpoint,
        Symmetric { .. } => Icon::Symmetric,
        Fix { .. } => Icon::Fix,
        _ => Icon::Dimension,
    }
}

/// "Parallel (line 4, line 9)".
pub fn constraint_label(sk: &Sketch, c: &Constraint) -> String {
    let refs: Vec<String> = c.kind.refs().iter().map(|r| entity_label(sk, *r)).collect();
    format!("{} ({})", kind_name(&c.kind), refs.join(", "))
}
