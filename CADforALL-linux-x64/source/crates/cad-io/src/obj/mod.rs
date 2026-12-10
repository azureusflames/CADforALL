//! Wavefront OBJ read/write with optional MTL colours.
//!
//! Read: `v`, `f` (polygons fan-triangulated, `v/vt/vn` and negative indices),
//! `o` starts a new body, `g` starts a new face id inside the current body
//! (or a new body with [`GroupMode::GroupsAsObjects`]), `usemtl` + `mtllib`
//! give colours. `vt`/`vn` are ignored.
//!
//! Write: one `o` per body, one `g face_<id>` per face id (so face ids
//! round-trip), optional `usemtl` per body colour.

mod mtl;
mod read;
mod write;
#[cfg(test)]
mod tests;

pub use mtl::{parse_mtl, write_mtl};
pub use read::read;
pub use write::{write, ObjOutput};

use crate::{MeshBody, Result};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroupMode {
    /// `o` → separate bodies, `g` → face ids (default).
    #[default]
    ObjectsAndFaceIds,
    /// Both `o` and `g` start separate bodies.
    GroupsAsObjects,
    /// Everything in one body; every `o`/`g` becomes a new face id.
    SingleBody,
}

#[derive(Clone, Debug, Default)]
pub struct ObjReadOptions {
    pub group_mode: GroupMode,
    /// Material name → RGBA colour (from an MTL file).
    pub materials: std::collections::HashMap<String, [f32; 4]>,
}

/// Read an OBJ file, loading `mtllib` files next to it for colours.
pub fn read_file(path: &Path, opts: &ObjReadOptions) -> Result<Vec<MeshBody>> {
    let text = String::from_utf8_lossy(&std::fs::read(path)?).into_owned();
    let mut opts = opts.clone();
    let dir = path.parent().unwrap_or(Path::new("."));
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("mtllib ")
            && let Ok(m) = std::fs::read_to_string(dir.join(rest.trim())) {
                opts.materials.extend(parse_mtl(&m));
            }
    }
    read(&text, &opts)
}

/// Write `path` (and `<stem>.mtl` next to it when `with_mtl` and colours exist).
pub fn write_file(path: &Path, bodies: &[MeshBody], with_mtl: bool) -> Result<()> {
    let mtl_name = path.with_extension("mtl");
    let mtl_file = mtl_name.file_name().and_then(|s| s.to_str()).unwrap_or("materials.mtl").to_string();
    let out = write(bodies, if with_mtl { Some(&mtl_file) } else { None });
    std::fs::write(path, out.obj)?;
    if let Some(m) = out.mtl {
        std::fs::write(mtl_name, m)?;
    }
    Ok(())
}
