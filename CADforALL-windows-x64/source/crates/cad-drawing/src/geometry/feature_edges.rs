//! Mesh adjacency, fallback feature edges and silhouette edges.

use super::{EdgeKind, FeatureEdge};
use cad_core::DVec3;
use cad_mesh::Mesh;
use std::collections::HashMap;

/// Edge → adjacent triangles, with vertices welded by exact position.
pub struct MeshAdjacency {
    /// Welded vertex index per mesh vertex.
    pub weld: Vec<u32>,
    /// (welded a, welded b) with a < b → up to two triangles (extra ones ignored).
    pub edges: Vec<([u32; 2], [u32; 2], u8)>,
}

impl MeshAdjacency {
    pub fn new(mesh: &Mesh) -> Self {
        let mut ids: HashMap<[u64; 3], u32> = HashMap::new();
        let weld: Vec<u32> = mesh
            .positions
            .iter()
            .map(|p| {
                let key = [p.x, p.y, p.z].map(|v| (v + 0.0).to_bits());
                let n = ids.len() as u32;
                *ids.entry(key).or_insert(n)
            })
            .collect();
        let mut map: HashMap<[u32; 2], usize> = HashMap::new();
        let mut edges: Vec<([u32; 2], [u32; 2], u8)> = Vec::new();
        for (t, tri) in mesh.triangles.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (weld[tri[k] as usize], weld[tri[(k + 1) % 3] as usize]);
                if a == b {
                    continue;
                }
                let key = [a.min(b), a.max(b)];
                let e = *map.entry(key).or_insert_with(|| {
                    edges.push(([tri[k], tri[(k + 1) % 3]], [u32::MAX; 2], 0));
                    edges.len() - 1
                });
                let entry = &mut edges[e];
                if entry.2 < 2 {
                    entry.1[entry.2 as usize] = t as u32;
                }
                entry.2 = entry.2.saturating_add(1);
            }
        }
        MeshAdjacency { weld, edges }
    }
}

fn normal(mesh: &Mesh, t: u32) -> DVec3 {
    let [a, b, c] = mesh.triangle(t as usize);
    (b - a).cross(c - a)
}

/// B-rep-like edges derived from a mesh: boundaries between different face
/// ids (tangent when the dihedral angle is below `tangent_angle`), creases
/// sharper than `crease_angle` inside one face id, and open boundaries.
pub fn feature_edges_from_mesh(mesh: &Mesh, adj: &MeshAdjacency, tangent_angle: f64, crease_angle: f64) -> Vec<FeatureEdge> {
    let mut out = Vec::new();
    for (verts, tris, count) in &adj.edges {
        let pts = vec![mesh.positions[verts[0] as usize], mesh.positions[verts[1] as usize]];
        if *count != 2 {
            out.push(FeatureEdge { points: pts, kind: EdgeKind::Sharp });
            continue;
        }
        let (n0, n1) = (normal(mesh, tris[0]), normal(mesh, tris[1]));
        let angle = n0.angle_between(n1);
        let same_face = mesh.face_ids.get(tris[0] as usize) == mesh.face_ids.get(tris[1] as usize);
        let kind = if same_face {
            (angle > crease_angle).then_some(EdgeKind::Sharp)
        } else if angle < tangent_angle {
            Some(EdgeKind::Tangent)
        } else {
            Some(EdgeKind::Sharp)
        };
        if let Some(kind) = kind {
            out.push(FeatureEdge { points: pts, kind });
        }
    }
    out
}

/// Silhouette edges w.r.t. view direction `dir` (toward the viewer): edges
/// inside one face id whose two triangles face opposite ways.
pub fn silhouette_edges(mesh: &Mesh, adj: &MeshAdjacency, dir: DVec3) -> Vec<[DVec3; 2]> {
    let front = |t: u32| {
        let n = normal(mesh, t);
        n.dot(dir) > 1e-9 * n.length()
    };
    adj.edges
        .iter()
        .filter(|(_, tris, count)| {
            *count == 2
                && mesh.face_ids.get(tris[0] as usize) == mesh.face_ids.get(tris[1] as usize)
                && front(tris[0]) != front(tris[1])
        })
        .map(|(v, _, _)| [mesh.positions[v[0] as usize], mesh.positions[v[1] as usize]])
        .collect()
}
