//! cad-kernel: hybrid B-rep geometry kernel for CADforALL.
//!
//! A [`Solid`] is a boundary representation — faces with exact surfaces
//! ([`cad_geom::Surface`]) and persistent [`FaceTag`]s, edges with curves and
//! [`EdgeTag`]s, vertices — plus a cached watertight tessellation whose
//! `face_ids` index the face table.
//!
//! * Feature builders ([`extrude`], [`revolve`], [`sweep`], [`loft`],
//!   [`primitives`]) construct exact faces directly and tessellate them with
//!   shared edge samples (watertight by construction).
//! * [`boolean`] runs `cad_mesh::boolean` on the tessellations and rebuilds
//!   the B-rep from triangle groups, keeping each face's exact surface.
//! * [`fillet`] / [`chamfer`] build exact tool solids per edge chain and
//!   boolean them; [`shell`] offsets faces along their surfaces; [`split`]
//!   clips by a plane.
//!
//! * [`direct`] — direct face edits on any body: offset / move / replace /
//!   draft / delete-with-heal (ADR-026).
//! * [`resolution`] — the build tolerances (thread-local scope set by
//!   regeneration: document model resolution / export quality, ADR-025).
//! * [`step`] — STEP export with exact surfaces, fitted edges and a per-face
//!   facet fallback.
//!
//! Units: millimetres and radians.

// Index-based loops mirror the textbook geometry algorithms.
#![allow(clippy::needless_range_loop)]

pub mod direct;
pub mod error;
pub mod features;
pub mod fillet;
pub mod ops;
pub mod query;
pub mod resolution;
pub mod solid;
pub mod step;
pub mod tess;

pub use cad_core::{EdgeTag, FaceTag, Role};
pub use cad_mesh::BoolOp;
pub use direct::{delete_faces, draft_angle_of, draft_faces, move_faces, offset_faces, replace_face, replace_with_surface};
pub use error::{KResult, KernelError};
pub use features::loft::loft;
pub use features::primitives;
pub use features::revolve::revolve;
pub use features::sweep::sweep;
pub use features::extrude::extrude;
pub use fillet::chamfer::{chamfer, chamfer_with, ChamferSpec};
pub use fillet::{fillet, fillet_with, FilletSpec};
pub use ops::boolean::boolean;
pub use ops::import::from_mesh;
pub use ops::shell::shell;
pub use ops::split::split;
pub use ops::transform::{circular_pattern, linear_pattern, mirror, transform_copy};
pub use query::chain::tangent_chain;
pub use query::check::{is_watertight, open_edge_count};
pub use query::display::{tessellate, DisplayEdge, DisplayMesh};
pub use resolution::{with_resolution, Resolution};
pub use query::inside::point_inside;
pub use query::info::{edge_curve, edge_info, face_info, EdgeInfo, EdgeKind, FaceInfo, FaceKind};
pub use query::mass::{mass_properties, MassProps};
pub use query::region::planar_face_region;
pub use query::samples::{edge_sample_points, face_sample_points};
pub use solid::{Edge, Face, FaceDef, OrientedEdge, Solid};
pub use step::{step_export, step_export_logged, step_export_solid, step_has_exact_faces, step_is_exact, step_report, StepReport};
