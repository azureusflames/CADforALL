//! Sketch data model: entities, constraints and the [`Sketch`] container.

mod builder;
mod constraint;
mod entity;
mod params;
mod query;
mod sketch;
mod text;

pub use constraint::{Constraint, ConstraintKind, Dimension};
pub use entity::{Entity, Geometry, SplineKind};
pub use params::ParamKey;
pub use sketch::Sketch;
pub use text::{HAlign, SketchText, VAlign};
