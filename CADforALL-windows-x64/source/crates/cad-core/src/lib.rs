//! cad-core: foundation types shared by every CADforALL crate.
//!
//! Internal conventions:
//! * All lengths are stored in **millimetres**, all angles in **radians**.
//! * Right-handed coordinate system, Z up for the default "Top" plane normal.

pub mod bbox;
pub mod frame;
pub mod math;
pub mod spatial;
pub mod tags;
pub mod tolerance;
pub mod union_find;
pub mod units;

pub use bbox::BBox3;
pub use frame::{Axis, Plane};
pub use math::*;
pub use spatial::PointGrid3;
pub use tags::{EdgeTag, FaceTag, Role};
pub use tolerance::*;
pub use union_find::{KeyedUnionFind, UnionFind};
pub use units::{AngleUnit, LengthUnit};
