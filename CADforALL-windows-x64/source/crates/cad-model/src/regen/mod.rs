//! Regeneration: replays the feature history to produce bodies, solved
//! sketches, planes and axes. Each feature kind has its own executor in
//! `features/`. Results are cached per feature so editing a late feature does
//! not recompute everything before it.

mod apply_op;
mod cache;
mod context;
mod error;
mod eval;
pub mod features;
mod resolve;
mod state;

pub use cache::RegenCache;
pub use context::Ctx;
pub use error::RegenError;
pub use eval::Evaluator;
pub use resolve::{resolve_axis, resolve_plane, resolve_regions};
pub use state::{Body, CosmeticThread, RegenState, SolvedSketch};

use crate::document::Document;
use crate::studio::PartStudio;

/// Regenerate a part studio from scratch (no cache).
pub fn regenerate(doc: &Document, studio: &PartStudio) -> RegenState {
    RegenCache::default().regenerate(doc, studio)
}

/// Regenerate a part studio from scratch at another build resolution (for
/// exports): nothing in `doc` changes and no undo step is recorded.
/// Returns None when `cancel` is set (checked between features).
pub fn regenerate_at(
    doc: &Document,
    studio: &PartStudio,
    res: cad_kernel::Resolution,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> Option<RegenState> {
    RegenCache::default().regenerate_with(doc, studio, res, cancel)
}
