//! cad-io: file import/export for CADforALL.
//!
//! Every format lives in its own module and exposes `read`/`write` functions
//! working on in-memory types, plus `read_file`/`write_file` path helpers.
//!
//! * [`stl`]   — ASCII + binary STL (auto-detected, vertices welded on read)
//! * [`obj`]   — Wavefront OBJ (+ optional MTL colours)
//! * [`threemf`] — 3MF core spec (zip container, objects, build items, colours)
//! * [`gltf`]  — glTF 2.0 (.glb binary and .gltf with embedded base64 buffers)
//! * [`step`]  — ISO 10303-21: parser, faceted B-rep export, B-rep import + tessellation
//! * [`dxf`]   — 2D DXF read (R12..R2018 ASCII) and R12 write
//! * [`svg`]   — SVG writer for 2D curves (drawings)
//! * [`format`] — [`FileFormat`] registry: extensions, detection, capabilities
//!
//! Mesh-based formats exchange [`MeshBody`] values (a named [`cad_mesh::Mesh`]
//! with a placement transform and optional colour). Units are millimetres.

pub mod common;
pub mod dxf;
pub mod error;
pub mod format;
pub mod gltf;
pub mod obj;
pub mod step;
pub mod stl;
pub mod svg;
pub mod threemf;

#[cfg(test)]
pub(crate) mod test_util;

pub use common::body::{ImportedBody, MeshBody};
pub use error::{IoError, Result};
pub use format::{import_mesh_file, export_mesh_file, FileFormat, FormatKind};
