//! Generic declarative feature-dialog framework (properties pane content).

pub mod model;
pub mod quantity;
pub mod view;

pub use model::{FeatureDialog, Field, FieldKind};
pub use quantity::{parse_quantity, parse_quantity_with, QuantityKind, Variables};
