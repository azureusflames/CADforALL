//! 3MF (3D Manufacturing Format) core specification.
//!
//! Write: zip with `[Content_Types].xml`, `_rels/.rels`, `3D/3dmodel.model`;
//! one `<object>` per body (local coordinates), a `<build><item>` with the
//! body transform, `<basematerials>` for colours, unit millimetre.
//!
//! Read: follows the root relationship, supports multiple objects, build
//! items with transforms, `<components>` (also production-extension
//! `p:path` references to other model parts), basematerials / colorgroup
//! colours and all core units (converted to mm).

mod model;
mod read;
mod write;
#[cfg(test)]
mod tests;

pub use read::read;
pub use write::{write, write_model_xml};

use crate::{MeshBody, Result};
use std::path::Path;

pub fn read_file(path: &Path) -> Result<Vec<MeshBody>> {
    read(&std::fs::read(path)?)
}

pub fn write_file(path: &Path, bodies: &[MeshBody]) -> Result<()> {
    std::fs::write(path, write(bodies)?)?;
    Ok(())
}

/// Millimetres per 3MF unit name.
pub fn unit_scale(unit: &str) -> f64 {
    match unit {
        "micron" => 0.001,
        "centimeter" => 10.0,
        "inch" => 25.4,
        "foot" => 304.8,
        "meter" => 1000.0,
        _ => 1.0,
    }
}
