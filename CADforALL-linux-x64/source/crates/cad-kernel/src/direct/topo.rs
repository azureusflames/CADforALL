//! Mesh adjacency used by the direct face edits: directed half-edges, the
//! faces around every vertex and per-face boundary loops (vertex cycles).

use cad_core::DVec3;
use cad_mesh::Mesh;
use std::collections::HashMap;

pub(crate) struct MeshTopo {
    /// Directed edge (a, b) -> triangle index.
    pub half: HashMap<(u32, u32), usize>,
    /// Per vertex: (face, area-weighted normal of that face's triangles at the vertex).
    pub vert_faces: Vec<Vec<(usize, DVec3)>>,
}

impl MeshTopo {
    pub fn new(m: &Mesh) -> MeshTopo {
        let mut half = HashMap::with_capacity(m.triangles.len() * 3);
        let mut vert_faces: Vec<Vec<(usize, DVec3)>> = vec![Vec::new(); m.positions.len()];
        for (i, t) in m.triangles.iter().enumerate() {
            let [a, b, c] = m.triangle(i);
            let n = (b - a).cross(c - a);
            let f = m.face_ids[i] as usize;
            for k in 0..3 {
                half.insert((t[k], t[(k + 1) % 3]), i);
                let list = &mut vert_faces[t[k] as usize];
                match list.iter_mut().find(|(g, _)| *g == f) {
                    Some((_, s)) => *s += n,
                    None => list.push((f, n)),
                }
            }
        }
        for l in &mut vert_faces {
            l.sort_by_key(|(f, _)| *f);
            for (_, n) in l.iter_mut() {
                *n = n.normalize_or_zero();
            }
        }
        MeshTopo { half, vert_faces }
    }

    /// Face of the triangle across the directed edge (a, b) (i.e. owning (b, a)).
    pub fn face_across(&self, m: &Mesh, a: u32, b: u32) -> Option<usize> {
        self.half.get(&(b, a)).map(|&t| m.face_ids[t] as usize)
    }

    pub fn touches(&self, v: usize, f: usize) -> bool {
        self.vert_faces[v].iter().any(|(g, _)| *g == f)
    }
}

/// Boundary loops (vertex cycles, in the triangles' orientation) of the
/// triangle set selected by `inside(triangle)`. A half-edge is on the
/// boundary when its twin is not selected.
pub(crate) fn boundary_loops(m: &Mesh, topo: &MeshTopo, inside: &dyn Fn(usize) -> bool) -> Vec<Vec<u32>> {
    let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut count = 0usize;
    for (i, t) in m.triangles.iter().enumerate() {
        if !inside(i) {
            continue;
        }
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if topo.half.get(&(b, a)).is_none_or(|&o| !inside(o)) {
                next.entry(a).or_default().push(b);
                count += 1;
            }
        }
    }
    let mut starts: Vec<u32> = next.keys().copied().collect();
    starts.sort_unstable();
    let mut loops = Vec::new();
    let mut used = 0usize;
    for s in starts {
        while next.get(&s).is_some_and(|v| !v.is_empty()) {
            let mut lp = vec![s];
            let mut cur = next.get_mut(&s).unwrap().pop().unwrap();
            used += 1;
            while cur != s && used <= count {
                lp.push(cur);
                let Some(list) = next.get_mut(&cur) else { break };
                let Some(n) = list.pop() else { break };
                used += 1;
                cur = n;
            }
            loops.push(lp);
        }
    }
    loops
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loops_of_a_box_face() {
        let b = crate::features::primitives::box_solid(1, 2.0, 2.0, 2.0).unwrap();
        let topo = MeshTopo::new(&b.mesh);
        let loops = boundary_loops(&b.mesh, &topo, &|t| b.mesh.face_ids[t] == 0);
        assert_eq!(loops.len(), 1);
        assert_eq!(loops[0].len(), 4);
        // Every vertex of a box touches exactly three faces.
        assert!(topo.vert_faces.iter().all(|l| l.len() == 3));
    }
}
