//! Drawing views and their definitions.

mod frames;
mod orientation;

pub use frames::{auxiliary_frame, projected_frame, section_frame, section_plane};
pub use orientation::{ViewFrame, ViewOrientation};

use cad_core::DVec2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ViewId(pub u64);

/// First-angle (ISO/Europe) or third-angle (ANSI/US) projection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ProjectionAngle {
    First,
    #[default]
    Third,
}

/// Where a projected view is placed relative to its parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Right,
    Left,
    Above,
    Below,
}

impl Side {
    /// Unit direction on the sheet from the parent toward this view.
    pub fn dir(self) -> DVec2 {
        match self {
            Side::Right => DVec2::X,
            Side::Left => DVec2::NEG_X,
            Side::Above => DVec2::Y,
            Side::Below => DVec2::NEG_Y,
        }
    }
}

/// Section hatch: angle in radians, spacing in sheet millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HatchPattern {
    pub angle: f64,
    pub spacing: f64,
}

impl Default for HatchPattern {
    fn default() -> Self {
        HatchPattern { angle: std::f64::consts::FRAC_PI_4, spacing: 2.5 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ViewKind {
    /// Independent view in a standard or custom orientation.
    Base { orientation: ViewOrientation },
    /// Orthographic projection of the parent, placed on `side`.
    Projected { parent: ViewId, side: Side },
    /// Section through the cutting line `line` (parent view-local coordinates).
    /// The viewer looks along the cutting plane normal `line_dir × parent_dir`
    /// reversed, i.e. material on the left of the line (seen in the parent) is kept.
    Section { parent: ViewId, line: [DVec2; 2], hatch: HatchPattern },
    /// Circular crop of the parent around `center` (parent view-local) with `radius` (model mm).
    Detail { parent: ViewId, center: DVec2, radius: f64 },
    /// View perpendicular to the edge `line` seen in the parent.
    Auxiliary { parent: ViewId, line: [DVec2; 2] },
}

impl ViewKind {
    pub fn parent(&self) -> Option<ViewId> {
        match self {
            ViewKind::Base { .. } => None,
            ViewKind::Projected { parent, .. }
            | ViewKind::Section { parent, .. }
            | ViewKind::Detail { parent, .. }
            | ViewKind::Auxiliary { parent, .. } => Some(*parent),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub id: ViewId,
    pub label: String,
    pub kind: ViewKind,
    /// Sheet mm per model mm.
    pub scale: f64,
    /// Sheet position (mm) of the view's local origin.
    pub position: DVec2,
    pub show_hidden: bool,
    pub show_tangent: bool,
    pub show_label: bool,
}

impl View {
    pub fn new(id: ViewId, kind: ViewKind, position: DVec2, scale: f64) -> Self {
        View { id, label: String::new(), kind, scale, position, show_hidden: false, show_tangent: true, show_label: true }
    }
    /// View-local → sheet coordinates.
    pub fn to_sheet(&self, p: DVec2) -> DVec2 {
        self.position + p * self.scale
    }
}
