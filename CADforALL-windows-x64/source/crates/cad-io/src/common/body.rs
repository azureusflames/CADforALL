//! The mesh body exchanged by all mesh formats.

use cad_core::DMat4;
use cad_mesh::Mesh;

/// A named mesh with a placement and an optional RGBA colour (0..1).
///
/// World coordinates are `transform * mesh.positions` (millimetres).
#[derive(Clone, Debug, PartialEq)]
pub struct MeshBody {
    pub name: String,
    pub mesh: Mesh,
    pub transform: DMat4,
    pub color: Option<[f32; 4]>,
}

/// Bodies produced by importers (same type as the exporter input).
pub type ImportedBody = MeshBody;

impl MeshBody {
    pub fn new(name: impl Into<String>, mesh: Mesh) -> Self {
        MeshBody { name: name.into(), mesh, transform: DMat4::IDENTITY, color: None }
    }
    pub fn with_color(mut self, c: [f32; 4]) -> Self {
        self.color = Some(c);
        self
    }
    pub fn with_transform(mut self, t: DMat4) -> Self {
        self.transform = t;
        self
    }
    /// The mesh with `transform` applied (orientation kept outward even for mirrors).
    pub fn world_mesh(&self) -> Mesh {
        if self.transform == DMat4::IDENTITY {
            return self.mesh.clone();
        }
        let mut m = self.mesh.clone();
        for p in &mut m.positions {
            *p = self.transform.transform_point3(*p);
        }
        if self.transform.determinant() < 0.0 {
            for t in &mut m.triangles {
                t.swap(1, 2);
            }
        }
        m
    }
}

/// Merge several bodies into a single world-space mesh.
pub fn merge_world(bodies: &[MeshBody]) -> Mesh {
    let mut out = Mesh::default();
    for b in bodies {
        let m = b.world_mesh();
        let off = out.positions.len() as u32;
        out.positions.extend_from_slice(&m.positions);
        out.triangles.extend(m.triangles.iter().map(|t| [t[0] + off, t[1] + off, t[2] + off]));
        let n = m.triangles.len();
        let mut f = m.face_ids.clone();
        f.resize(n, 0);
        out.face_ids.extend(f);
    }
    out
}

/// Face id of triangle `i`, tolerating meshes whose `face_ids` is short.
pub fn face_id(m: &Mesh, i: usize) -> u32 {
    m.face_ids.get(i).copied().unwrap_or(0)
}

/// Drop triangles that reference missing vertices (defensive for writers).
pub fn valid_triangle(m: &Mesh, t: &[u32; 3]) -> bool {
    let n = m.positions.len() as u32;
    t[0] < n && t[1] < n && t[2] < n
}
