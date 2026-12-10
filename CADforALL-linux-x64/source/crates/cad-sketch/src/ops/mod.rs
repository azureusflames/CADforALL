//! Editing operations on sketches. All functions mutate the sketch and return
//! the ids of created / affected entities.

mod arcs;
mod chamfer;
mod construction;
mod copy;
mod corner;
mod delete;
mod extend;
mod fillet;
mod mirror;
mod offset;
mod pattern;
mod polygon;
mod shapes;
mod slot;
mod split;
mod trim;

pub use arcs::{arc_3pt, center_point_arc, circle_3pt, tangent_arc};
pub use chamfer::chamfer;
pub use construction::{construction_line, convert_to_construction};
pub use corner::{find_corner, Corner};
pub use delete::{delete_constraint, delete_entities, delete_entity};
pub use extend::extend;
pub use fillet::fillet;
pub use mirror::mirror;
pub use offset::offset;
pub use pattern::{circular_pattern, linear_pattern};
pub use polygon::{polygon, PolygonIds};
pub use shapes::{center_rectangle, rectangle};
pub use slot::{slot, SlotIds};
pub use split::split_at;
pub use trim::trim;
