//! Tool identifiers and their mapping from actions.

use crate::input::Action;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolKind {
    Select,
    Line,
    Rectangle,
    CenterRectangle,
    Circle,
    Circle3Point,
    Arc3Point,
    TangentArc,
    CenterArc,
    Ellipse,
    Spline,
    Polygon,
    Slot,
    Point,
    Trim,
    Extend,
    Split,
    Offset,
    Fillet,
    Chamfer,
    Mirror,
    LinearPattern,
    CircularPattern,
    UseEdges,
    Dimension,
    Text,
    /// Two-point image calibration (started from the underlay panel).
    CalibrateImage,
}

impl ToolKind {
    pub fn from_action(a: Action) -> Option<ToolKind> {
        use ToolKind as K;
        Some(match a {
            Action::SketchSelect => K::Select,
            Action::SketchLine => K::Line,
            Action::SketchRectangle => K::Rectangle,
            Action::SketchCenterRectangle => K::CenterRectangle,
            Action::SketchCircle => K::Circle,
            Action::SketchCircle3Point => K::Circle3Point,
            Action::SketchArc => K::Arc3Point,
            Action::SketchTangentArc => K::TangentArc,
            Action::SketchCenterPointArc => K::CenterArc,
            Action::SketchEllipse => K::Ellipse,
            Action::SketchSpline => K::Spline,
            Action::SketchPolygon => K::Polygon,
            Action::SketchSlot => K::Slot,
            Action::SketchPoint => K::Point,
            Action::SketchTrim => K::Trim,
            Action::SketchExtend => K::Extend,
            Action::SketchSplit => K::Split,
            Action::SketchOffset => K::Offset,
            Action::SketchFillet => K::Fillet,
            Action::SketchChamfer => K::Chamfer,
            Action::SketchMirror => K::Mirror,
            Action::SketchLinearPattern => K::LinearPattern,
            Action::SketchCircularPattern => K::CircularPattern,
            Action::SketchUseEdges => K::UseEdges,
            Action::Dimension => K::Dimension,
            Action::SketchText => K::Text,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        use ToolKind as K;
        match self {
            K::Select => "Select",
            K::Line => "Line",
            K::Rectangle => "Corner rectangle",
            K::CenterRectangle => "Center rectangle",
            K::Circle => "Center circle",
            K::Circle3Point => "3-point circle",
            K::Arc3Point => "3-point arc",
            K::TangentArc => "Tangent arc",
            K::CenterArc => "Center-point arc",
            K::Ellipse => "Ellipse",
            K::Spline => "Spline",
            K::Polygon => "Polygon",
            K::Slot => "Slot",
            K::Point => "Point",
            K::Trim => "Trim",
            K::Extend => "Extend",
            K::Split => "Split",
            K::Offset => "Offset",
            K::Fillet => "Fillet",
            K::Chamfer => "Chamfer",
            K::Mirror => "Mirror",
            K::LinearPattern => "Linear pattern",
            K::CircularPattern => "Circular pattern",
            K::UseEdges => "Use (project)",
            K::Dimension => "Dimension",
            K::Text => "Text",
            K::CalibrateImage => "Calibrate image",
        }
    }
}
