//! Direct face edits on any body (feature output, imported STEP, meshes):
//! offset, move, replace, draft and delete-with-heal.
//!
//! The edits work on the solid's tessellation and the exact surfaces kept
//! per face (ADR-002/017): changed faces get new surfaces, every affected
//! vertex is re-intersected with the (new or unchanged) surfaces of all
//! faces it touches (Newton on the linearised constraints), planar faces
//! whose boundary moved are re-triangulated from their boundary loops and
//! the B-rep is rebuilt with the same face tags. Edits that would change the
//! topology (a face shrinking to nothing, a neighbour that cannot reach the
//! new surface) are reported as errors instead of producing broken bodies.
//! See ADR-026.

mod change;
mod draft;
mod heal;
mod movefaces;
mod offset;
mod rebuild;
mod replace;
mod solve;
mod tjunction;
mod topo;

pub use draft::{draft_angle_of, draft_faces};
pub use heal::delete_faces;
pub use movefaces::move_faces;
pub use offset::{offset_faces, offset_faces_multi};
pub use replace::{replace_face, replace_with_surface};
