//! 2D engineering drawings from 3D meshes for CADforALL.
//!
//! * Data model (serde): [`Drawing`] with a [`Sheet`], [`TitleBlock`],
//!   [`View`]s and [`Annotation`]s.
//! * View computation: [`Drawing::compute_view`] runs hidden-line removal
//!   ([`hlr`]) over caller-supplied [`SourceBody`]s (mesh + transform +
//!   B-rep feature edges) and produces a [`ViewGeometry`].
//! * Rendering: [`render::render_drawing`] turns everything into sheet-space
//!   [`render::Primitive`]s that the SVG, DXF (R12) and PDF 1.4 exporters consume.
//!
//! Coordinates: view-local 2D coordinates are model millimetres (true size);
//! sheet coordinates are millimetres with the origin at the bottom-left corner.

pub mod annotation;
pub mod detail;
pub mod drawing;
pub mod export;
pub mod geometry;
pub mod hlr;
pub mod render;
pub mod section;
pub mod sheet;
pub mod title_block;
pub mod view;

#[cfg(test)]
mod test_meshes;
#[cfg(test)]
mod tests;

pub use annotation::{AnchorPoint, Annotation, AnnotationKind, DimStyle};
pub use drawing::Drawing;
pub use geometry::{EdgeKind, FeatureEdge, HatchRegion, Polyline2, SourceBody, ThreadMark, ViewGeometry};
pub use sheet::{Margins, Orientation, Sheet, SheetSize};
pub use title_block::TitleBlock;
pub use view::{HatchPattern, ProjectionAngle, Side, View, ViewFrame, ViewId, ViewKind, ViewOrientation};

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum DrawingError {
    #[error("unknown view {0:?}")]
    UnknownView(ViewId),
    #[error("view parent chain is cyclic at {0:?}")]
    CyclicParent(ViewId),
    #[error("invalid view definition: {0}")]
    InvalidView(String),
}
