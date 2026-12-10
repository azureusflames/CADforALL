//! Sample points of faces and edges (for measuring distances).

use crate::solid::Solid;
use cad_core::{DVec3, EdgeTag, FaceTag};
use std::collections::BTreeSet;

/// Tessellation vertices of a face (unique) plus triangle centroids.
pub fn face_sample_points(s: &Solid, face: FaceTag) -> Vec<DVec3> {
    let Some(fi) = s.face_index(face) else { return Vec::new() };
    let mut verts = BTreeSet::new();
    let mut out = Vec::new();
    for (i, &f) in s.mesh.face_ids.iter().enumerate() {
        if f as usize == fi {
            let t = s.mesh.triangles[i];
            verts.extend(t);
            let [a, b, c] = s.mesh.triangle(i);
            out.push((a + b + c) / 3.0);
        }
    }
    let mut pts: Vec<DVec3> = verts.into_iter().map(|v| s.mesh.positions[v as usize]).collect();
    pts.extend(out);
    pts
}

/// Sampled points of an edge (in edge direction).
pub fn edge_sample_points(s: &Solid, edge: EdgeTag) -> Vec<DVec3> {
    s.edge(edge).map(|e| e.points.clone()).unwrap_or_default()
}
