//! The parts an assembly can instantiate, supplied by the host each frame.
//!
//! The host (model backend) builds one [`PartEntry`] per body of every part
//! studio. `part_ref` uses the format `"<studio item id>/<body id>"` and is
//! stored in instances as `cad_assembly::PartRef::Part(part_ref)`.

use cad_assembly::util::MassProperties;
use cad_assembly::PartRef;
use cad_kernel::DisplayMesh;

#[derive(Clone, Debug)]
pub struct PartEntry {
    /// `"<studio item id>/<body id>"`.
    pub part_ref: String,
    /// Display name, e.g. "Part Studio 1 / Bracket".
    pub name: String,
    /// Tessellation in part coordinates (face ids index `face_tags`).
    pub mesh: DisplayMesh,
    pub mass: Option<MassProperties>,
    /// Changes whenever the part geometry changes (e.g. a regeneration counter
    /// or a hash). Used to invalidate cached scenes.
    pub revision: u64,
}

impl PartEntry {
    pub fn new(part_ref: impl Into<String>, name: impl Into<String>, mesh: DisplayMesh) -> Self {
        PartEntry { part_ref: part_ref.into(), name: name.into(), mesh, mass: None, revision: 0 }
    }
    pub fn as_part_ref(&self) -> PartRef {
        PartRef::Part(self.part_ref.clone())
    }
}

#[derive(Clone, Debug, Default)]
pub struct PartLibrary {
    pub parts: Vec<PartEntry>,
}

impl PartLibrary {
    pub fn new(parts: Vec<PartEntry>) -> Self {
        PartLibrary { parts }
    }
    pub fn get(&self, r: &PartRef) -> Option<&PartEntry> {
        match r {
            PartRef::Part(s) => self.parts.iter().find(|p| &p.part_ref == s),
            PartRef::SubAssembly(_) => None,
        }
    }
    pub fn get_str(&self, s: &str) -> Option<&PartEntry> {
        self.parts.iter().find(|p| p.part_ref == s)
    }
    /// Combined revision of all parts (cheap change detection).
    pub fn revision(&self) -> u64 {
        self.parts.iter().fold(self.parts.len() as u64, |h, p| {
            h.wrapping_mul(0x100_0000_01b3).wrapping_add(p.revision ^ p.mesh.mesh.triangles.len() as u64)
        })
    }
}

/// Split a part reference `"<studio>/<body>"` into its two halves.
pub fn split_part_ref(s: &str) -> Option<(&str, &str)> {
    s.split_once('/')
}

/// Build a part reference string.
pub fn make_part_ref(studio: impl std::fmt::Display, body: impl std::fmt::Display) -> String {
    format!("{studio}/{body}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn part_ref_format() {
        let s = make_part_ref(3, "b7");
        assert_eq!(s, "3/b7");
        assert_eq!(split_part_ref(&s), Some(("3", "b7")));
    }
}
