//! Assemble a [`Solid`] from a face table and a tessellation.

use super::components::split_components;
use super::topology::extract_topology;
use super::weld::weld_mesh;
use super::{Face, Solid};
use crate::error::{KResult, KernelError};
use cad_core::FaceTag;
use cad_geom::Surface;
use cad_mesh::Mesh;

/// Face definition handed to [`Solid::from_parts`].
#[derive(Clone, Debug, PartialEq)]
pub struct FaceDef {
    pub tag: FaceTag,
    pub surface: Surface,
}

impl FaceDef {
    pub fn new(tag: FaceTag, surface: Surface) -> Self {
        FaceDef { tag, surface }
    }
}

/// Weld tolerance relative to the model size.
pub(crate) fn weld_tol(mesh: &Mesh) -> f64 {
    (mesh.bbox().diagonal() * 1e-9).max(1e-9)
}

impl Solid {
    /// Build a solid from face definitions and a closed mesh whose
    /// `face_ids` index `defs`. Welds vertices, orients the mesh outward,
    /// splits faces into connected components (deterministic unique tags),
    /// derives face orientation flags and the edge/vertex topology.
    pub fn from_parts(defs: Vec<FaceDef>, mesh: Mesh) -> KResult<Solid> {
        if mesh.triangles.is_empty() {
            return Err(KernelError::EmptyResult);
        }
        if defs.is_empty() || mesh.face_ids.len() != mesh.triangles.len() {
            return Err(KernelError::InvalidInput("mesh face_ids length mismatch or empty face table".into()));
        }
        let npos = mesh.positions.len();
        let ndefs = defs.len() as u32;
        if mesh.triangles.iter().any(|t| t.iter().any(|&v| v as usize >= npos || !mesh.positions[v as usize].is_finite()))
            || mesh.face_ids.iter().any(|&f| f >= ndefs)
        {
            return Err(KernelError::InvalidInput("mesh vertex or face index out of bounds".into()));
        }
        let tol = weld_tol(&mesh);
        let (positions, triangles, kept) = weld_mesh(&mesh.positions, &mesh.triangles, tol);
        let face_ids: Vec<u32> = kept.iter().map(|&i| mesh.face_ids[i]).collect();
        let mut m = Mesh { positions, triangles, face_ids };
        if m.triangles.is_empty() {
            return Err(KernelError::EmptyResult);
        }
        if m.volume() < 0.0 {
            for t in &mut m.triangles {
                t.swap(1, 2);
            }
        }
        let (faces, m) = split_components(&defs, m);
        let mut faces: Vec<Face> = faces
            .into_iter()
            .map(|d| Face { tag: d.tag, surface: d.surface, reversed: false, loops: Vec::new() })
            .collect();
        orient_faces(&mut faces, &m);
        let mut s = Solid { faces, edges: Vec::new(), vertices: Vec::new(), mesh: m, exact: false };
        extract_topology(&mut s);
        Ok(s)
    }
}

/// Set `Face::reversed` by comparing the surface's natural normal with the
/// (outward) triangle normals.
fn orient_faces(faces: &mut [Face], m: &Mesh) {
    let mut votes = vec![0.0f64; faces.len()];
    let mut total = vec![0usize; faces.len()];
    for &fid in &m.face_ids {
        total[fid as usize] += 1;
    }
    let mut seen = vec![0usize; faces.len()];
    for (i, &fid) in m.face_ids.iter().enumerate() {
        let f = &faces[fid as usize];
        if matches!(f.surface, Surface::Faceted) {
            continue;
        }
        // Sample at most ~24 triangles per face (projection can be costly).
        let k = seen[fid as usize];
        seen[fid as usize] += 1;
        let step = (total[fid as usize] / 24).max(1);
        if !k.is_multiple_of(step) {
            continue;
        }
        let [a, b, c] = m.triangle(i);
        let tn = (b - a).cross(c - a);
        let centroid = (a + b + c) / 3.0;
        if let Some(n) = f.surface.normal_at_point(centroid) {
            votes[fid as usize] += n.dot(tn);
        }
    }
    for (f, v) in faces.iter_mut().zip(votes) {
        f.reversed = v < 0.0;
    }
}
