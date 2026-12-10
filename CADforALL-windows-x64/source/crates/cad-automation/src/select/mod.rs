//! Geometry selection: stable face/edge ids and declarative selectors that
//! let an AI say "the top face" or "the edges of the top face" without
//! seeing the model. Implemented as `Ctx` methods (see `face`/`edge`).

pub mod dir;
pub mod edge;
pub mod face;
pub mod ids;

pub use ids::{edge_id, edge_ref_id, face_id, face_ref_id};
