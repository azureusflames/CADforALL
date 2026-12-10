//! Drawing annotations: dimensions, notes, center marks, leaders, GD&T.
//!
//! Geometry references are stored as view-local 2D points (model mm) with an
//! optional associativity id so the model layer can re-resolve them after a
//! regeneration. Annotations without a view use sheet coordinates.

mod format;
mod render;

pub use format::DimStyle;
pub use render::render_annotation;

use crate::view::ViewId;
use cad_core::DVec2;
use serde::{Deserialize, Serialize};

/// A referenced point: view-local position plus optional associativity id.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AnchorPoint {
    pub local: DVec2,
    pub assoc: Option<u64>,
}

impl AnchorPoint {
    pub fn new(x: f64, y: f64) -> Self {
        AnchorPoint { local: DVec2::new(x, y), assoc: None }
    }
}

impl From<DVec2> for AnchorPoint {
    fn from(local: DVec2) -> Self {
        AnchorPoint { local, assoc: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinearOrientation {
    Horizontal,
    Vertical,
    Aligned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrdinateAxis {
    X,
    Y,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum AnnotationKind {
    /// `offset`: sheet-mm distance from the reference points to the dimension line
    /// (positive = up / right / left-normal of p1→p2).
    Linear { p1: AnchorPoint, p2: AnchorPoint, orientation: LinearOrientation, offset: f64, text_override: Option<String> },
    Radius { center: AnchorPoint, on_circle: AnchorPoint, text_override: Option<String> },
    Diameter { center: AnchorPoint, on_circle: AnchorPoint, text_override: Option<String> },
    /// Angle at `vertex` from `p1` to `p2` (counter-clockwise); arc radius in sheet mm.
    Angle { vertex: AnchorPoint, p1: AnchorPoint, p2: AnchorPoint, radius: f64, text_override: Option<String> },
    /// Ordinate distance from `origin` along an axis; text placed at `text_offset` (sheet mm) from the point.
    Ordinate { origin: AnchorPoint, point: AnchorPoint, axis: OrdinateAxis, text_offset: DVec2 },
    /// Text at a position; `height` in sheet mm (0 = style default).
    Note { position: AnchorPoint, text: String, height: f64 },
    /// Cross at a circle center; `size` = half arm length in sheet mm.
    CenterMark { center: AnchorPoint, size: f64 },
    Centerline { p1: AnchorPoint, p2: AnchorPoint },
    /// Arrow at `points[0]`, text after the last point.
    Leader { points: Vec<AnchorPoint>, text: String },
    /// Feature control frame: cells such as ["⌖", "0.05", "A", "B"].
    Gdt { position: AnchorPoint, cells: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Annotation {
    pub id: u64,
    pub view: Option<ViewId>,
    pub kind: AnnotationKind,
}

impl Annotation {
    /// Measured value in internal units (mm or radians), if this is a dimension.
    pub fn measured_value(&self) -> Option<f64> {
        match &self.kind {
            AnnotationKind::Linear { p1, p2, orientation, .. } => {
                let d = p2.local - p1.local;
                Some(match orientation {
                    LinearOrientation::Horizontal => d.x.abs(),
                    LinearOrientation::Vertical => d.y.abs(),
                    LinearOrientation::Aligned => d.length(),
                })
            }
            AnnotationKind::Radius { center, on_circle, .. } => Some((on_circle.local - center.local).length()),
            AnnotationKind::Diameter { center, on_circle, .. } => Some(2.0 * (on_circle.local - center.local).length()),
            AnnotationKind::Angle { vertex, p1, p2, .. } => {
                let a = (p1.local - vertex.local).angle_to(p2.local - vertex.local);
                Some(if a < 0.0 { a + std::f64::consts::TAU } else { a })
            }
            AnnotationKind::Ordinate { origin, point, axis, .. } => {
                let d = point.local - origin.local;
                Some(match axis {
                    OrdinateAxis::X => d.x,
                    OrdinateAxis::Y => d.y,
                })
            }
            _ => None,
        }
    }

    /// Formatted dimension text (override or measured value).
    pub fn text(&self, style: &DimStyle) -> Option<String> {
        let over = match &self.kind {
            AnnotationKind::Linear { text_override, .. }
            | AnnotationKind::Radius { text_override, .. }
            | AnnotationKind::Diameter { text_override, .. }
            | AnnotationKind::Angle { text_override, .. } => text_override.clone(),
            AnnotationKind::Note { text, .. } | AnnotationKind::Leader { text, .. } => return Some(text.clone()),
            _ => None,
        };
        if over.is_some() {
            return over;
        }
        let v = self.measured_value()?;
        Some(match &self.kind {
            AnnotationKind::Radius { .. } => format!("R{}", style.length(v)),
            AnnotationKind::Diameter { .. } => format!("\u{d8}{}", style.length(v)),
            AnnotationKind::Angle { .. } => style.angle(v),
            _ => style.length(v),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn measured_texts() {
        let s = DimStyle::default();
        let lin = Annotation {
            id: 1,
            view: None,
            kind: AnnotationKind::Linear { p1: AnchorPoint::new(0.0, 0.0), p2: AnchorPoint::new(30.0, 4.0), orientation: LinearOrientation::Horizontal, offset: 5.0, text_override: None },
        };
        assert_eq!(lin.text(&s).unwrap(), "30.00");
        let dia = Annotation { id: 2, view: None, kind: AnnotationKind::Diameter { center: AnchorPoint::new(0.0, 0.0), on_circle: AnchorPoint::new(0.0, 6.0), text_override: None } };
        assert_eq!(dia.text(&s).unwrap(), "\u{d8}12.00");
        let ang = Annotation {
            id: 3,
            view: None,
            kind: AnnotationKind::Angle { vertex: AnchorPoint::new(0.0, 0.0), p1: AnchorPoint::new(1.0, 0.0), p2: AnchorPoint::new(0.0, 1.0), radius: 10.0, text_override: None },
        };
        assert_eq!(ang.text(&s).unwrap(), "90.0\u{b0}");
    }
}
