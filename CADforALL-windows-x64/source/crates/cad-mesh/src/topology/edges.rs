//! Undirected edge map and boundary queries.

use crate::Mesh;
use std::collections::HashMap;

/// Undirected edge key (smaller vertex index first).
pub type EdgeKey = (u32, u32);

#[inline]
pub fn edge_key(a: u32, b: u32) -> EdgeKey {
    if a < b { (a, b) } else { (b, a) }
}

/// Map from undirected edge to the (triangle, local edge) uses. Local edge
/// `k` of triangle `t` goes from `t[k]` to `t[(k+1)%3]`.
#[derive(Clone, Debug, Default)]
pub struct EdgeMap {
    pub map: HashMap<EdgeKey, Vec<(u32, u8)>>,
}

impl EdgeMap {
    pub fn new(mesh: &Mesh) -> Self {
        let mut map: HashMap<EdgeKey, Vec<(u32, u8)>> = HashMap::with_capacity(mesh.triangles.len() * 2);
        for (ti, t) in mesh.triangles.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if a != b {
                    map.entry(edge_key(a, b)).or_default().push((ti as u32, k as u8));
                }
            }
        }
        EdgeMap { map }
    }
    /// Uses of edge (a, b).
    pub fn uses(&self, a: u32, b: u32) -> &[(u32, u8)] {
        self.map.get(&edge_key(a, b)).map(|v| v.as_slice()).unwrap_or(&[])
    }
    /// Triangles sharing local edge `k` of triangle `t` (excluding `t`).
    pub fn neighbors<'a>(&'a self, mesh: &Mesh, t: u32, k: usize) -> impl Iterator<Item = u32> + 'a {
        let tri = mesh.triangles[t as usize];
        self.uses(tri[k], tri[(k + 1) % 3]).iter().map(|u| u.0).filter(move |&o| o != t)
    }
}

/// Directed edges (as they appear in triangles) not matched by an opposite
/// directed edge. Sorted for determinism.
pub fn boundary_edges(mesh: &Mesh) -> Vec<[u32; 2]> {
    let mut count: HashMap<(u32, u32), i32> = HashMap::new();
    for t in &mesh.triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if a != b {
                *count.entry((a, b)).or_default() += 1;
            }
        }
    }
    let mut out = Vec::new();
    for (&(a, b), &c) in &count {
        let r = count.get(&(b, a)).copied().unwrap_or(0);
        for _ in 0..(c - r).max(0) {
            out.push([a, b]);
        }
    }
    out.sort_unstable();
    out
}

/// True if every directed edge is matched by an opposite one (watertight and
/// consistently oriented). An empty mesh counts as closed.
pub fn is_closed(mesh: &Mesh) -> bool {
    boundary_edges(mesh).is_empty()
}

/// Boundary edges chained into loops of vertex indices (each loop follows the
/// triangle edge direction). Open chains (non-manifold boundary) are returned too.
pub fn boundary_loops(mesh: &Mesh) -> Vec<Vec<u32>> {
    let edges = boundary_edges(mesh);
    let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
    for e in &edges {
        next.entry(e[0]).or_default().push(e[1]);
    }
    for v in next.values_mut() {
        v.sort_unstable();
        v.reverse();
    }
    let mut loops = Vec::new();
    for e in &edges {
        let Some(list) = next.get_mut(&e[0]) else { continue };
        let Some(pos) = list.iter().position(|&x| x == e[1]) else { continue };
        list.remove(pos);
        let mut lp = vec![e[0]];
        let mut cur = e[1];
        while cur != e[0] {
            lp.push(cur);
            match next.get_mut(&cur).and_then(|l| l.pop()) {
                Some(n) => cur = n,
                None => break,
            }
        }
        loops.push(lp);
    }
    loops
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::cuboid;
    use cad_core::DVec3;

    #[test]
    fn box_closed_and_open() {
        let mut m = cuboid(DVec3::ZERO, DVec3::ONE);
        assert!(is_closed(&m));
        m.triangles.pop();
        m.face_ids.pop();
        assert_eq!(boundary_edges(&m).len(), 3);
        let loops = boundary_loops(&m);
        assert_eq!(loops.len(), 1);
        assert_eq!(loops[0].len(), 3);
    }
}
