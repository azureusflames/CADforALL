//! STEP (ISO 10303-21).
//!
//! * [`parser`] — tolerant Part 21 parser into an entity graph.
//! * [`export`] — meshes → faceted B-rep (AP214, planar ADVANCED_FACEs).
//! * [`import`] — B-rep import (analytic + NURBS surfaces), assemblies,
//!   units, colours → watertight tessellated bodies.

pub mod export;
pub mod import;
pub mod parser;

pub use export::{write, StepWriteOptions};
pub use import::{read, read_with, ImportOptions};

use crate::{MeshBody, Result};
use std::path::Path;

pub fn read_file(path: &Path) -> Result<Vec<MeshBody>> {
    read(&String::from_utf8_lossy(&std::fs::read(path)?))
}

pub fn write_file(path: &Path, bodies: &[MeshBody]) -> Result<()> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("model.step");
    let opts = StepWriteOptions { file_name: name.to_string(), ..Default::default() };
    std::fs::write(path, write(bodies, &opts)?)?;
    Ok(())
}
