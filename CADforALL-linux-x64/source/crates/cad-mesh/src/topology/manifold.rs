//! Edge- and vertex-manifoldness checks.

use super::{edge_key, EdgeKey, EdgeMap, UnionFind};
use crate::Mesh;
use std::collections::HashMap;

/// Edges used by more than two triangles, or twice in the same direction.
pub fn non_manifold_edges(mesh: &Mesh) -> Vec<EdgeKey> {
    let em = EdgeMap::new(mesh);
    let mut out: Vec<EdgeKey> = em
        .map
        .iter()
        .filter(|(_, uses)| {
            if uses.len() > 2 {
                return true;
            }
            if uses.len() == 2 {
                let dir = |u: &(u32, u8)| mesh.triangles[u.0 as usize][u.1 as usize];
                return dir(&uses[0]) == dir(&uses[1]);
            }
            false
        })
        .map(|(k, _)| *k)
        .collect();
    out.sort_unstable();
    out
}

/// True if every edge has at most two consistently oriented triangles and the
/// triangles around each vertex form a single fan (boundaries allowed).
pub fn is_manifold(mesh: &Mesh) -> bool {
    if !non_manifold_edges(mesh).is_empty() {
        return false;
    }
    if mesh.triangles.iter().any(|t| t[0] == t[1] || t[1] == t[2] || t[0] == t[2]) {
        return false;
    }
    // Vertex fans: union triangle corners around each vertex through shared edges.
    let mut corners: HashMap<u32, Vec<u32>> = HashMap::new();
    for (ti, t) in mesh.triangles.iter().enumerate() {
        for &v in t {
            corners.entry(v).or_default().push(ti as u32);
        }
    }
    for (v, tris) in corners {
        let mut uf = UnionFind::new(tris.len());
        let mut by_edge: HashMap<EdgeKey, usize> = HashMap::new();
        for (li, &t) in tris.iter().enumerate() {
            for &w in &mesh.triangles[t as usize] {
                if w == v {
                    continue;
                }
                match by_edge.get(&edge_key(v, w)) {
                    Some(&o) => uf.union(o as u32, li as u32),
                    None => {
                        by_edge.insert(edge_key(v, w), li);
                    }
                }
            }
        }
        let r = uf.find(0);
        if (1..tris.len() as u32).any(|i| uf.find(i) != r) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::cuboid;
    use cad_core::DVec3;

    #[test]
    fn two_boxes_sharing_vertex_not_manifold() {
        let a = cuboid(DVec3::ZERO, DVec3::ONE);
        assert!(is_manifold(&a));
        let mut m = a.clone();
        m.append(&cuboid(DVec3::ONE, DVec3::splat(2.0)));
        let m = crate::repair::weld(&m, 1e-9);
        assert!(crate::topology::is_closed(&m));
        assert!(!is_manifold(&m));
    }
}
