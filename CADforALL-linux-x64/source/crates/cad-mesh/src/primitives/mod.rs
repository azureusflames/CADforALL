//! Primitive closed mesh generators (outward oriented). Used by tests and by
//! other crates for quick solids.

mod cuboid;
mod revolved;
mod sphere;

pub use cuboid::{cuboid, cube};
pub use revolved::{cylinder, cylinder_between, frustum};
pub use sphere::sphere;
