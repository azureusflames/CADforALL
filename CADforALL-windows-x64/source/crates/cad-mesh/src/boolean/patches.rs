//! Flood-fill of fragments into patches bounded by intersection curves.

use super::retri::Frag;
use crate::topology::{edge_key, EdgeKey, UnionFind};
use std::collections::{HashMap, HashSet};

/// Groups the fragments at `idx` (indices into `frags`) into patches.
/// Returns the patches as lists of fragment indices (deterministic order).
pub fn patches(frags: &[Frag], idx: &[usize], marks: &HashSet<EdgeKey>) -> Vec<Vec<usize>> {
    let mut uf = UnionFind::new(idx.len());
    let mut first: HashMap<EdgeKey, u32> = HashMap::new();
    for (li, &fi) in idx.iter().enumerate() {
        let v = frags[fi].v;
        for k in 0..3 {
            let e = edge_key(v[k], v[(k + 1) % 3]);
            if marks.contains(&e) {
                continue;
            }
            match first.get(&e) {
                Some(&o) => uf.union(o, li as u32),
                None => {
                    first.insert(e, li as u32);
                }
            }
        }
    }
    let mut group: HashMap<u32, usize> = HashMap::new();
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (li, &fi) in idx.iter().enumerate() {
        let r = uf.find(li as u32);
        let g = *group.entry(r).or_insert_with(|| {
            out.push(Vec::new());
            out.len() - 1
        });
        out[g].push(fi);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marked_edge_separates() {
        let frags = vec![Frag { v: [0, 1, 2], src: 0 }, Frag { v: [2, 1, 3], src: 0 }, Frag { v: [3, 1, 4], src: 0 }];
        let none = HashSet::new();
        assert_eq!(patches(&frags, &[0, 1, 2], &none).len(), 1);
        let marks: HashSet<EdgeKey> = [edge_key(1, 2)].into_iter().collect();
        assert_eq!(patches(&frags, &[0, 1, 2], &marks), vec![vec![0], vec![1, 2]]);
    }
}
