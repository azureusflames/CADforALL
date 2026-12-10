//! cad-model: the parametric document.
//!
//! * [`Document`] — variables, part studios (feature histories), assemblies, drawings.
//! * [`feature`] — feature definitions (one file per feature kind).
//! * [`regen`] — regeneration engine (one executor per feature kind) with caching.
//! * [`History`] — undo/redo.
//! * [`Session`] — document + history + regeneration caches: the API used by the GUI.
//! * [`file`] — native `.cadfa` format.

pub mod document;
pub mod export;
pub mod expr;
pub mod feature;
pub mod file;
pub mod history;
pub mod ids;
pub mod measure;
pub mod parts;
pub mod print_ops;
pub mod refs;
pub mod regen;
pub mod resolution;
pub mod session;
pub mod studio;

pub use document::Document;
pub use expr::Expr;
pub use feature::{Feature, FeatureKind};
pub use history::History;
pub use ids::{BodyId, FeatureId, ItemId};
pub use refs::*;
pub use resolution::{ExportPreset, ExportQuality, ModelResolution, ResolutionPreset};
pub use regen::{Body, CosmeticThread, RegenState, SolvedSketch};
pub use session::Session;
pub use studio::PartStudio;
