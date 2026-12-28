//! STL: ASCII and binary, auto-detected on read, vertices welded on read.
//!
//! ASCII files may contain several `solid` blocks; each becomes one body.

mod ascii;
mod binary;
#[cfg(test)]
mod tests;

use crate::common::weld::Welder;
use crate::{MeshBody, Result};
use cad_core::DVec3;
use cad_mesh::Mesh;
use std::path::Path;

pub use ascii::{read_ascii, write_ascii};
pub use binary::{is_binary, read_binary, write_binary};

/// True when `data` looks like valid UTF-8 ASCII STL text (with optional UTF-8 BOM).
fn looks_like_ascii_stl(data: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(data).ok()?;
    let trimmed = text.trim_start_matches(['\u{feff}', ' ', '\t', '\r', '\n']);
    if !trimmed.starts_with("solid") {
        return None;
    }
    // Disambiguate from padded binary STLs whose 80-byte header starts with "solid":
    // ASCII STLs must contain an ASCII keyword ("facet" or "endsolid") and no NUL bytes.
    if trimmed.contains('\0') || (!trimmed.contains("facet") && !trimmed.contains("endsolid")) {
        return None;
    }
    Some(trimmed)
}

/// Read STL bytes (binary or ASCII auto-detected).
pub fn read(data: &[u8]) -> Result<Vec<MeshBody>> {
    if is_binary(data) && looks_like_ascii_stl(data).is_none() {
        read_binary(data).map(|b| vec![b])
    } else if let Some(text) = looks_like_ascii_stl(data) {
        read_ascii(text)
    } else {
        // Not ASCII: try binary leniently (truncated/padded/oversized files).
        read_binary(data).map(|b| vec![b])
    }
}

pub fn read_file(path: &Path) -> Result<Vec<MeshBody>> {
    read(&std::fs::read(path)?)
}

/// Write all bodies (world space) into one STL file.
pub fn write_file(path: &Path, bodies: &[MeshBody], binary: bool) -> Result<()> {
    if binary {
        std::fs::write(path, write_binary(bodies))?;
    } else {
        std::fs::write(path, write_ascii(bodies))?;
    }
    Ok(())
}

/// Accumulates facets into a welded mesh.
pub(crate) struct SoupBuilder {
    welder: Welder,
    tris: Vec<[u32; 3]>,
}

impl SoupBuilder {
    pub fn new() -> Self {
        SoupBuilder { welder: Welder::new(0.0), tris: Vec::new() }
    }
    pub fn push(&mut self, v: [DVec3; 3]) {
        if v.iter().any(|p| !p.is_finite()) {
            return;
        }
        let t = v.map(|p| self.welder.add(p));
        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
            self.tris.push(t);
        }
    }
    pub fn finish(self) -> Mesh {
        let n = self.tris.len();
        Mesh { positions: self.welder.positions, triangles: self.tris, face_ids: vec![0; n] }
    }
}
