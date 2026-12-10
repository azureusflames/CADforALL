//! glTF 2.0: `.glb` (binary) and `.gltf` (JSON with embedded base64 buffer).
//!
//! Write: one mesh + node per body (positions, smooth normals split at face-id
//! borders and sharp creases, u32 indices), one PBR material per colour.
//! A root node converts CAD space (Z up, mm) to glTF space (Y up, metres).
//!
//! Read: `.glb` or `.gltf` with embedded (data URI) or external buffers;
//! node hierarchy (matrix or TRS), triangle lists/strips/fans; each node mesh
//! becomes a body baked into CAD space (Z up, mm), one face id per primitive.

mod accessor;
mod normals;
mod read;
mod write;
#[cfg(test)]
mod tests;

pub use read::{read_glb, read_gltf};
pub use write::{write_glb, write_gltf};

use crate::{MeshBody, Result};
use cad_core::{DMat4, DVec4};
use std::path::Path;

/// glTF (Y up, metres) → CAD (Z up, mm).
pub fn gltf_to_cad() -> DMat4 {
    DMat4::from_cols(
        DVec4::new(1000.0, 0.0, 0.0, 0.0),
        DVec4::new(0.0, 0.0, 1000.0, 0.0),
        DVec4::new(0.0, -1000.0, 0.0, 0.0),
        DVec4::new(0.0, 0.0, 0.0, 1.0),
    )
}

/// Read `.glb` or `.gltf` (external buffers resolved next to the file).
pub fn read_file(path: &Path) -> Result<Vec<MeshBody>> {
    let data = std::fs::read(path)?;
    if data.starts_with(b"glTF") {
        return read_glb(&data);
    }
    let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    read_gltf(&String::from_utf8_lossy(&data), &|uri: &str| {
        let clean = uri.split(['?', '#']).next().unwrap_or(uri).replace("%20", " ");
        if clean.contains("..") || Path::new(&clean).is_absolute() {
            return None;
        }
        std::fs::read(dir.join(clean)).ok()
    })
}

/// Write `.glb` or `.gltf` depending on the extension.
pub fn write_file(path: &Path, bodies: &[MeshBody]) -> Result<()> {
    let is_glb = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("glb"));
    if is_glb {
        std::fs::write(path, write_glb(bodies)?)?;
    } else {
        std::fs::write(path, write_gltf(bodies)?)?;
    }
    Ok(())
}
