//! Image underlays (ADR-031): reference pictures on the sketch plane.
//!
//! * [`ImageData`] — the original PNG/JPEG file bytes, shared (`Arc`) and stored
//!   base64-encoded inside the document so files stay self-contained. Bytes are
//!   interned by content key; [`with_compact_blobs`] serialises only the key (for
//!   undo snapshots and regeneration hashes — cheap even with large pictures).
//! * [`ImageUnderlay`] — placement (origin, mm per pixel, rotation), opacity,
//!   lock / visibility flags and two-point calibration.
//! * [`decode_rgba`] — pure-Rust PNG (`png`) / JPEG (`zune-jpeg`) decoding to RGBA8.
//!
//! Underlays are references only: never part of regions, solids or exports.

mod blob;
mod decode;
mod model;

pub use blob::{with_compact_blobs, ImageData};
pub use decode::{decode_rgba, sniff_format, ImageFormat, RgbaImage};
pub use model::{ImageUnderlay, UnderlayError, MAX_IMAGE_BYTES, WARN_IMAGE_BYTES};
