//! cad-inspect: non-destructive inspection of solids (nothing here changes a model).
//!
//! CONTRACT (used by cad-app, cad-automation and cad-model):
//! * [`section`] — live section views: [`section::SectionSpec`] (1–3 clip
//!   planes, "keep inside" box or "cut corner" mode), CPU clipping of triangles
//!   and polylines with the same rule the GPU shader uses, and solid cap
//!   polygons (+ hatch lines) on the cut computed from `cad_mesh::section`.
//!   [`section::CapCache`] caches caps per body so dragging the offset only
//!   re-sections what changed.
//! * [`print`] — 3D-print checks on closed triangle meshes: overhang map,
//!   wall thickness (inward ray casting on a BVH), small holes/pins, build
//!   orientation ranking, split planes for a build volume, dowel positions on a
//!   cut, and a summary (volume, filament, watertightness).
//!
//! Units: millimetres, radians internally; angles in settings are degrees.

pub mod print;
pub mod section;
