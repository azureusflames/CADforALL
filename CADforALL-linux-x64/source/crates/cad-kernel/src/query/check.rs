//! Validity checks.

use cad_mesh::Mesh;
use std::collections::HashMap;

/// True if every directed edge of the mesh has exactly one opposite twin
/// (closed, consistently oriented, edge-manifold).
pub fn is_watertight(m: &Mesh) -> bool {
    let mut count: HashMap<(u32, u32), i32> = HashMap::new();
    for t in &m.triangles {
        for k in 0..3 {
            *count.entry((t[k], t[(k + 1) % 3])).or_insert(0) += 1;
        }
    }
    !m.triangles.is_empty() && count.iter().all(|(&(a, b), &c)| c == 1 && count.get(&(b, a)) == Some(&1))
}

/// Number of boundary / non-manifold directed edges (0 for a watertight mesh).
pub fn open_edge_count(m: &Mesh) -> usize {
    let mut count: HashMap<(u32, u32), i32> = HashMap::new();
    for t in &m.triangles {
        for k in 0..3 {
            *count.entry((t[k], t[(k + 1) % 3])).or_insert(0) += 1;
        }
    }
    count.iter().filter(|(k, c)| **c != 1 || count.get(&(k.1, k.0)) != Some(&1)).count()
}
