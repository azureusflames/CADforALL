//! Snap / auto-constraint inference for interactive sketching.

mod align;
mod snap;

pub use snap::{best_snap, infer_snaps, InferOptions, Snap, SnapKind};
