//! Face normals and crease-aware vertex normals (for shading).

use super::{EdgeMap, UnionFind};
use crate::Mesh;
use cad_core::DVec3;
use std::collections::HashMap;

/// Unit normal of every triangle (zero for degenerate triangles).
pub fn face_normals(mesh: &Mesh) -> Vec<DVec3> {
    (0..mesh.triangles.len())
        .map(|i| {
            let [a, b, c] = mesh.triangle(i);
            (b - a).cross(c - a).normalize_or_zero()
        })
        .collect()
}

/// Mesh with per-vertex normals; vertices are split along creases.
#[derive(Clone, Debug, Default)]
pub struct ShadedMesh {
    pub positions: Vec<DVec3>,
    pub normals: Vec<DVec3>,
    pub triangles: Vec<[u32; 3]>,
    pub face_ids: Vec<u32>,
    /// Original mesh vertex of each output vertex.
    pub source_vertex: Vec<u32>,
}

/// Angle-weighted vertex normals. Adjacent triangles are smoothed together
/// when their normals differ by less than `crease_angle` (radians) and, if
/// `split_face_ids`, they share the same face id.
pub fn vertex_normals(mesh: &Mesh, crease_angle: f64, split_face_ids: bool) -> ShadedMesh {
    let fn_ = face_normals(mesh);
    let nt = mesh.triangles.len();
    let mut uf = UnionFind::new(nt * 3);
    let em = EdgeMap::new(mesh);
    let cos_c = crease_angle.cos();
    let corner = |t: u32, v: u32| -> u32 {
        let k = mesh.triangles[t as usize].iter().position(|&x| x == v).unwrap_or(0);
        t * 3 + k as u32
    };
    for (&(a, b), uses) in &em.map {
        if uses.len() != 2 {
            continue;
        }
        let (t0, t1) = (uses[0].0, uses[1].0);
        if split_face_ids && mesh.face_ids.get(t0 as usize).copied().unwrap_or(0) != mesh.face_ids.get(t1 as usize).copied().unwrap_or(0) {
            continue;
        }
        if fn_[t0 as usize].dot(fn_[t1 as usize]) < cos_c {
            continue;
        }
        uf.union(corner(t0, a), corner(t1, a));
        uf.union(corner(t0, b), corner(t1, b));
    }
    let mut out = ShadedMesh::default();
    let mut group_vertex: HashMap<u32, u32> = HashMap::new();
    let mut corner_vertex = vec![0u32; nt * 3];
    for (t, &tri_norm) in fn_.iter().enumerate() {
        for k in 0..3 {
            let c = (t * 3 + k) as u32;
            let r = uf.find(c);
            let src = mesh.triangles[t][k];
            let v = *group_vertex.entry(r).or_insert_with(|| {
                out.positions.push(mesh.positions[src as usize]);
                out.normals.push(DVec3::ZERO);
                out.source_vertex.push(src);
                (out.positions.len() - 1) as u32
            });
            corner_vertex[c as usize] = v;
            // Angle weight at this corner.
            let p = mesh.triangle(t);
            let (e1, e2) = (p[(k + 1) % 3] - p[k], p[(k + 2) % 3] - p[k]);
            let w = e1.angle_between(e2);
            if w.is_finite() {
                out.normals[v as usize] += tri_norm * w;
            }
        }
        let c = t * 3;
        out.triangles.push([corner_vertex[c], corner_vertex[c + 1], corner_vertex[c + 2]]);
        out.face_ids.push(mesh.face_ids.get(t).copied().unwrap_or(0));
    }
    for n in &mut out.normals {
        *n = n.normalize_or_zero();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::{cuboid, sphere};

    #[test]
    fn box_corners_split() {
        let m = cuboid(DVec3::ZERO, DVec3::ONE);
        let s = vertex_normals(&m, 0.5, true);
        assert_eq!(s.positions.len(), 24);
        assert!(s.normals.iter().all(|n| (n.length() - 1.0).abs() < 1e-12));
    }

    #[test]
    fn sphere_smooth() {
        let m = sphere(DVec3::ZERO, 1.0, 16, 8);
        let s = vertex_normals(&m, 1.0, true);
        assert_eq!(s.positions.len(), m.positions.len());
        for (p, n) in s.positions.iter().zip(&s.normals) {
            assert!(p.normalize().dot(*n) > 0.97);
        }
    }
}
