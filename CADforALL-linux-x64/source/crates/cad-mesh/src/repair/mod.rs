//! Mesh repair: welding, degenerate / sliver removal, duplicate faces,
//! consistent orientation and simple hole filling.

mod duplicates;
mod holes;
mod orient;
mod slivers;
mod weld;

pub use duplicates::remove_duplicate_faces;
pub use holes::fill_holes;
pub use orient::orient_consistent;
pub use slivers::{remove_degenerate, remove_slivers};
pub use weld::{compact, weld, weld_positions};

use crate::Mesh;

/// Full clean-up pass: weld within `tol`, drop degenerate triangles and
/// slivers, remove duplicate / cancelling faces, orient consistently.
pub fn repair(mesh: &Mesh, tol: f64) -> Mesh {
    let m = weld(mesh, tol);
    let m = remove_degenerate(&m, tol);
    let m = remove_duplicate_faces(&m);
    let m = orient_consistent(&m);
    compact(&m)
}
