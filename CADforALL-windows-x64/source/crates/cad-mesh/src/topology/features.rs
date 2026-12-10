//! Feature edges (B-rep edges on a mesh) chained into polylines.

use super::{edge_key, EdgeKey, EdgeMap};
use crate::Mesh;
use cad_core::DVec3;
use std::collections::{BTreeMap, HashMap};

/// Face id used for the missing side of a boundary edge.
pub const BOUNDARY_FACE: u32 = u32::MAX;

/// A chain of feature edges between the same pair of face ids.
#[derive(Clone, Debug, PartialEq)]
pub struct FeatureEdge {
    /// Sorted pair of adjacent face ids (equal ids for sharp edges inside one
    /// face; `BOUNDARY_FACE` for open boundaries).
    pub faces: (u32, u32),
    /// Mesh vertex indices along the chain (first == last is NOT repeated for
    /// closed chains; see `closed`).
    pub vertices: Vec<u32>,
    pub points: Vec<DVec3>,
    pub closed: bool,
}

fn tri_normal(mesh: &Mesh, t: u32) -> DVec3 {
    let [a, b, c] = mesh.triangle(t as usize);
    (b - a).cross(c - a).normalize_or_zero()
}

/// Edges between triangles of different face ids, edges whose dihedral angle
/// exceeds `angle` (radians), and boundary edges, chained per face-id pair.
/// Output is deterministic (sorted by face pair, then by first vertex).
pub fn feature_edges(mesh: &Mesh, angle: f64) -> Vec<FeatureEdge> {
    let em = EdgeMap::new(mesh);
    let cos_t = angle.cos();
    let mut groups: BTreeMap<(u32, u32), Vec<EdgeKey>> = BTreeMap::new();
    for (&key, uses) in &em.map {
        let fid = |u: &(u32, u8)| mesh.face_ids[u.0 as usize];
        let pair = match uses.len() {
            1 => Some((fid(&uses[0]), BOUNDARY_FACE)),
            2 => {
                let (fa, fb) = (fid(&uses[0]), fid(&uses[1]));
                let sharp = tri_normal(mesh, uses[0].0).dot(tri_normal(mesh, uses[1].0)) < cos_t;
                (fa != fb || sharp).then_some((fa.min(fb), fa.max(fb)))
            }
            _ => {
                let mut ids: Vec<u32> = uses.iter().map(fid).collect();
                ids.sort_unstable();
                Some((ids[0], ids[ids.len() - 1]))
            }
        };
        if let Some(p) = pair {
            groups.entry(p).or_default().push(key);
        }
    }
    let mut out = Vec::new();
    for (pair, mut edges) in groups {
        edges.sort_unstable();
        for (verts, closed) in chain(&edges) {
            let points = verts.iter().map(|&v| mesh.positions[v as usize]).collect();
            out.push(FeatureEdge { faces: pair, vertices: verts, points, closed });
        }
    }
    out
}

/// Chains undirected edges into polylines; breaks at vertices of degree != 2.
fn chain(edges: &[EdgeKey]) -> Vec<(Vec<u32>, bool)> {
    let mut adj: HashMap<u32, Vec<u32>> = HashMap::new();
    for &(a, b) in edges {
        adj.entry(a).or_default().push(b);
        adj.entry(b).or_default().push(a);
    }
    for v in adj.values_mut() {
        v.sort_unstable();
    }
    let mut used: std::collections::HashSet<EdgeKey> = std::collections::HashSet::new();
    let mut out = Vec::new();
    let mut starts: Vec<u32> = adj.keys().copied().filter(|v| adj[v].len() != 2).collect();
    starts.sort_unstable();
    let walk = |start: u32, used: &mut std::collections::HashSet<EdgeKey>| -> Option<(Vec<u32>, bool)> {
        let first = *adj[&start].iter().find(|&&n| !used.contains(&edge_key(start, n)))?;
        let mut verts = vec![start];
        let mut cur = first;
        used.insert(edge_key(start, cur));
        loop {
            if cur == start {
                return Some((verts, true));
            }
            verts.push(cur);
            if adj[&cur].len() != 2 {
                return Some((verts, false));
            }
            let Some(n) = adj[&cur].iter().copied().find(|&n| !used.contains(&edge_key(cur, n))) else {
                return Some((verts, false));
            };
            used.insert(edge_key(cur, n));
            cur = n;
        }
    };
    for s in starts {
        while let Some(c) = walk(s, &mut used) {
            out.push(c);
        }
    }
    for &(a, _) in edges {
        while let Some(c) = walk(a, &mut used) {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::{cuboid, cylinder};

    #[test]
    fn box_has_twelve_edges() {
        let m = cuboid(DVec3::ZERO, DVec3::ONE);
        let f = feature_edges(&m, 0.5);
        assert_eq!(f.len(), 12);
        assert!(f.iter().all(|e| e.vertices.len() == 2 && !e.closed));
    }

    #[test]
    fn cylinder_has_two_circles() {
        let m = cylinder(DVec3::ZERO, 1.0, 2.0, 32);
        let f = feature_edges(&m, 0.5);
        assert_eq!(f.len(), 2);
        assert!(f.iter().all(|e| e.closed && e.vertices.len() == 32));
    }
}
