//! Drawing tools: state machines driven by sheet clicks.

pub mod annots;
pub mod preview;
pub mod views;

use cad_core::DVec2;
use cad_drawing::ViewId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DimKind {
    Horizontal,
    Vertical,
    Aligned,
    Radius,
    Diameter,
    Angle,
}

impl DimKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Horizontal => "Horizontal dimension",
            Self::Vertical => "Vertical dimension",
            Self::Aligned => "Aligned dimension",
            Self::Radius => "Radius dimension",
            Self::Diameter => "Diameter dimension",
            Self::Angle => "Angle dimension",
        }
    }
}

/// Something picked in a view for a dimension (view-local mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DimPick {
    Point(DVec2),
    Line(DVec2, DVec2),
    Circle(DVec2, f64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum DrawTool {
    Select,
    BaseView,
    Projected { parent: Option<ViewId> },
    Section { parent: Option<ViewId>, line: Vec<DVec2> },
    Detail { parent: Option<ViewId>, center: Option<DVec2>, radius: Option<f64> },
    Dim { kind: DimKind, view: Option<ViewId>, picks: Vec<DimPick> },
    Note,
    CenterMark,
    Centerline { view: Option<ViewId>, first: Option<DVec2> },
}

impl DrawTool {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::BaseView => "Base view",
            Self::Projected { .. } => "Projected view",
            Self::Section { .. } => "Section view",
            Self::Detail { .. } => "Detail view",
            Self::Dim { kind, .. } => kind.label(),
            Self::Note => "Note",
            Self::CenterMark => "Center mark",
            Self::Centerline { .. } => "Centerline",
        }
    }

    /// Instruction for the status line.
    pub fn hint(&self) -> &'static str {
        match self {
            Self::Select => "Click to select, drag views to move them",
            Self::BaseView => "Click on the sheet to place the base view",
            Self::Projected { parent: None } => "Click the view to project from",
            Self::Projected { .. } => "Move toward a side and click to place the projected view",
            Self::Section { parent: None, .. } => "Click the view to cut",
            Self::Section { line, .. } if line.len() < 2 => "Click two points of the cutting line",
            Self::Section { .. } => "Click to place the section view",
            Self::Detail { parent: None, .. } => "Click the view to detail",
            Self::Detail { center: None, .. } => "Click the detail circle center",
            Self::Detail { radius: None, .. } => "Click to set the detail circle radius",
            Self::Detail { .. } => "Click to place the detail view",
            Self::Dim { kind: DimKind::Radius | DimKind::Diameter, picks, .. } if picks.is_empty() => "Click a circle or arc",
            Self::Dim { kind: DimKind::Angle, picks, .. } if picks.len() < 2 => "Click two lines",
            Self::Dim { picks, .. } if picks.is_empty() => "Click a point or an edge",
            Self::Dim { picks, .. } if matches!(picks[..], [DimPick::Point(_)]) => "Click the second point",
            Self::Dim { .. } => "Click to place the dimension",
            Self::Note => "Click to place the note (text in the panel)",
            Self::CenterMark => "Click a circle or arc",
            Self::Centerline { first: None, .. } => "Click the first point",
            Self::Centerline { .. } => "Click the second point",
        }
    }
}
