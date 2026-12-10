//! Spatial queries: ray picking, closest point, point containment,
//! mesh/mesh interference.

mod closest;
mod inside;
mod interference;
mod pick;

pub use closest::{closest_point, ClosestHit};
pub use inside::{point_in_mesh, point_in_mesh_fast, winding_number};
pub use interference::{interference_volume, interferes, surfaces_intersect};
pub use pick::{ray_pick, ray_pick_all, RayHit};
