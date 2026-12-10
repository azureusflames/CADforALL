//! Connected components (shells) and bodies (outer shell + voids).

use super::{EdgeMap, UnionFind};
use crate::Mesh;
use std::collections::HashMap;

/// Triangle indices of each edge-connected component, in order of first triangle.
pub fn connected_components(mesh: &Mesh) -> Vec<Vec<u32>> {
    let em = EdgeMap::new(mesh);
    let mut uf = UnionFind::new(mesh.triangles.len());
    for uses in em.map.values() {
        for w in uses.windows(2) {
            uf.union(w[0].0, w[1].0);
        }
    }
    let mut groups: HashMap<u32, usize> = HashMap::new();
    let mut out: Vec<Vec<u32>> = Vec::new();
    for t in 0..mesh.triangles.len() as u32 {
        let r = uf.find(t);
        let gi = *groups.entry(r).or_insert_with(|| {
            out.push(Vec::new());
            out.len() - 1
        });
        out[gi].push(t);
    }
    out
}

/// Compacted mesh containing only the given triangles.
pub fn submesh(mesh: &Mesh, tris: &[u32]) -> Mesh {
    let mut remap: HashMap<u32, u32> = HashMap::new();
    let mut m = Mesh::new();
    for &t in tris {
        let tri = mesh.triangles[t as usize];
        let nt = tri.map(|v| {
            *remap.entry(v).or_insert_with(|| {
                m.positions.push(mesh.positions[v as usize]);
                (m.positions.len() - 1) as u32
            })
        });
        m.triangles.push(nt);
        m.face_ids.push(mesh.face_ids.get(t as usize).copied().unwrap_or(0));
    }
    m
}

/// One mesh per connected component (shell).
pub fn split_components(mesh: &Mesh) -> Vec<Mesh> {
    connected_components(mesh).iter().map(|c| submesh(mesh, c)).collect()
}

/// Groups shells into bodies: every inward-facing shell (negative volume, a
/// void) is attached to the smallest outward shell containing it.
pub fn split_bodies(mesh: &Mesh) -> Vec<Mesh> {
    let shells = split_components(mesh);
    let vols: Vec<f64> = shells.iter().map(|s| s.volume()).collect();
    let mut bodies: Vec<Mesh> = Vec::new();
    let mut outer_idx: Vec<usize> = Vec::new();
    for (i, s) in shells.iter().enumerate() {
        if vols[i] >= 0.0 {
            outer_idx.push(i);
            bodies.push(s.clone());
        }
    }
    for (i, s) in shells.iter().enumerate() {
        if vols[i] >= 0.0 {
            continue;
        }
        let p = s.positions[s.triangles[0][0] as usize];
        let host = outer_idx
            .iter()
            .enumerate()
            .filter(|(_, oi)| crate::query::winding_number(&shells[**oi], p) > 0.5)
            .min_by(|a, b| vols[*a.1].total_cmp(&vols[*b.1]))
            .map(|(bi, _)| bi);
        match host {
            Some(bi) => bodies[bi].append(s),
            None => bodies.push(s.clone()),
        }
    }
    bodies
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::cuboid;
    use cad_core::DVec3;

    #[test]
    fn shells_and_bodies() {
        let mut m = cuboid(DVec3::ZERO, DVec3::splat(10.0));
        let mut void = cuboid(DVec3::splat(2.0), DVec3::splat(4.0));
        crate::transform::flip(&mut void);
        m.append(&void);
        m.append(&cuboid(DVec3::splat(20.0), DVec3::splat(21.0)));
        assert_eq!(split_components(&m).len(), 3);
        let bodies = split_bodies(&m);
        assert_eq!(bodies.len(), 2);
        assert!((bodies[0].volume() - (1000.0 - 8.0)).abs() < 1e-9);
    }
}
