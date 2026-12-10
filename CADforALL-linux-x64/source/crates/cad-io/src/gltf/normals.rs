//! Vertex splitting with smooth normals per face id and crease angle.

use crate::common::normals::tri_normal;
use cad_core::DVec3;
use cad_mesh::Mesh;

/// Render-ready vertex arrays.
pub struct RenderMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

const CREASE_COS: f64 = 0.766; // 40 degrees

/// Split vertices so that normals are averaged only between triangles with the
/// same face id whose normals are within the crease angle.
pub fn build_render_mesh(m: &Mesh) -> RenderMesh {
    let nv = m.positions.len();
    let tris: Vec<[u32; 3]> = m.triangles.iter().copied().filter(|t| crate::common::body::valid_triangle(m, t)).collect();
    let fids: Vec<u32> = m.triangles.iter().enumerate()
        .filter(|(_, t)| crate::common::body::valid_triangle(m, t))
        .map(|(i, _)| m.face_ids.get(i).copied().unwrap_or(0)).collect();
    let tn: Vec<DVec3> = tris.iter().map(|t| { let [a, b, c] = t.map(|i| m.positions[i as usize]); tri_normal(a, b, c) }).collect();
    let ta: Vec<f64> = tris.iter().map(|t| { let [a, b, c] = t.map(|i| m.positions[i as usize]); (b - a).cross(c - a).length() }).collect();
    // incident (triangle, corner) per vertex
    let mut inc: Vec<Vec<(usize, usize)>> = vec![Vec::new(); nv];
    for (ti, t) in tris.iter().enumerate() {
        for k in 0..3 {
            inc[t[k] as usize].push((ti, k));
        }
    }
    let mut out = RenderMesh { positions: Vec::new(), normals: Vec::new(), indices: vec![0; tris.len() * 3] };
    for (v, list) in inc.iter().enumerate() {
        // clusters: (face id, reference normal, accumulated normal, output index)
        let mut clusters: Vec<(u32, DVec3, DVec3, Vec<usize>)> = Vec::new();
        for &(ti, k) in list {
            let n = tn[ti];
            let found = clusters.iter_mut().find(|c| c.0 == fids[ti] && c.1.dot(n) >= CREASE_COS);
            match found {
                Some(c) => {
                    c.2 += n * ta[ti];
                    c.3.push(ti * 3 + k);
                }
                None => clusters.push((fids[ti], n, n * ta[ti], vec![ti * 3 + k])),
            }
        }
        let p = m.positions[v];
        for (_, r, acc, slots) in clusters {
            let n = if acc.length_squared() > 0.0 { acc.normalize() } else { r };
            let idx = out.positions.len() as u32;
            out.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            out.normals.push([n.x as f32, n.y as f32, n.z as f32]);
            for s in slots {
                out.indices[s] = idx;
            }
        }
    }
    out
}
