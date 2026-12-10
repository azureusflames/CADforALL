//! 3D-print checks on closed triangle meshes (non-destructive).
//!
//! * [`overhang`] — per-triangle overhang classes relative to a build direction.
//! * [`thickness`] — wall thickness by inward ray casting (cad-mesh BVH).
//! * [`features`] — holes / pins below a printable diameter (B-rep faces).
//! * [`orient`] — rank candidate build orientations.
//! * [`bed`] — does the part fit the build volume; split planes if not.
//! * [`dowel`] — alignment dowel positions on a cut.
//! * [`summary`] — volume, filament, bounding box vs bed, watertightness.
//! * [`palette`] — overlay colours and legends shared by GUI and CLI renders.

pub mod bed;
pub mod dowel;
pub mod features;
pub mod frame;
pub mod orient;
pub mod overhang;
pub mod palette;
pub mod report;
mod settings;
pub mod summary;
pub mod thickness;
#[cfg(test)]
mod tests;

pub use settings::PrintSettings;
