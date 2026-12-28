//! Duplicate and cancelling (opposite) face removal.

use crate::Mesh;
use std::collections::HashMap;

/// Removes exact duplicate triangles (keeps the first) and pairs of
/// triangles over the same vertices with opposite orientation (both removed).
pub fn remove_duplicate_faces(mesh: &Mesh) -> Mesh {
    let canon = |t: [u32; 3]| -> ([u32; 3], bool) {
        // Rotate so the smallest index is first; record orientation.
        let k = (0..3).min_by_key(|&i| t[i]).unwrap_or(0);
        let r = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
        if r[1] < r[2] { (r, true) } else { ([r[0], r[2], r[1]], false) }
    };
    let mut groups: HashMap<[u32; 3], Vec<(usize, bool)>> = HashMap::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        let (k, o) = canon(*t);
        groups.entry(k).or_default().push((i, o));
    }
    let mut keep = vec![true; mesh.triangles.len()];
    for list in groups.values() {
        if list.len() < 2 {
            continue;
        }
        let pos: Vec<usize> = list.iter().filter(|x| x.1).map(|x| x.0).collect();
        let neg: Vec<usize> = list.iter().filter(|x| !x.1).map(|x| x.0).collect();
        for &i in list.iter().map(|x| &x.0) {
            keep[i] = false;
        }
        // Net orientation decides what survives (at most one triangle).
        if pos.len() > neg.len() {
            keep[pos[0]] = true;
        } else if neg.len() > pos.len() {
            keep[neg[0]] = true;
        }
    }
    let mut m = Mesh { positions: mesh.positions.clone(), triangles: Vec::new(), face_ids: Vec::new() };
    for (i, &kept) in keep.iter().enumerate() {
        if kept {
            m.triangles.push(mesh.triangles[i]);
            m.face_ids.push(mesh.face_ids.get(i).copied().unwrap_or(0));
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::DVec3;

    #[test]
    fn cancels_opposites() {
        let m = Mesh {
            positions: vec![DVec3::ZERO, DVec3::X, DVec3::Y],
            triangles: vec![[0, 1, 2], [1, 0, 2], [1, 2, 0], [2, 1, 0], [0, 1, 2]],
            face_ids: vec![0, 1, 2, 3, 4],
        };
        let r = remove_duplicate_faces(&m);
        assert_eq!(r.triangles.len(), 1);
        assert_eq!(r.face_ids, vec![0]);
    }
}
