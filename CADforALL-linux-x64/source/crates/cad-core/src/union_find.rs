//! Disjoint-set forests with path halving and deterministic union by smaller root.

use std::collections::HashMap;
use std::hash::Hash;

/// Dense `0..n` disjoint-set forest (`u32` indices; smaller root wins).
#[derive(Clone, Debug, Default)]
pub struct UnionFind {
    parent: Vec<u32>,
}

impl UnionFind {
    pub fn new(n: usize) -> Self {
        UnionFind { parent: (0..n as u32).collect() }
    }
    pub fn len(&self) -> usize {
        self.parent.len()
    }
    pub fn is_empty(&self) -> bool {
        self.parent.is_empty()
    }
    /// Adds one singleton set, returning its id.
    pub fn push(&mut self) -> u32 {
        let i = self.parent.len() as u32;
        self.parent.push(i);
        i
    }
    pub fn find(&mut self, mut x: u32) -> u32 {
        while self.parent[x as usize] != x {
            let p = self.parent[x as usize];
            self.parent[x as usize] = self.parent[p as usize];
            x = p;
        }
        x
    }
    /// Merges the sets of `a` and `b`; the smaller root wins.
    pub fn union(&mut self, a: u32, b: u32) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
            self.parent[hi as usize] = lo;
        }
    }
}

/// Sparse disjoint-set forest keyed by arbitrary `Copy + Eq + Hash + Ord` ids.
#[derive(Clone, Debug, Default)]
pub struct KeyedUnionFind<K: Copy + Eq + Hash + Ord> {
    parent: HashMap<K, K>,
}

impl<K: Copy + Eq + Hash + Ord> KeyedUnionFind<K> {
    pub fn new() -> Self {
        KeyedUnionFind { parent: HashMap::new() }
    }
    pub fn find(&mut self, x: K) -> K {
        let mut r = x;
        while let Some(&p) = self.parent.get(&r) {
            if p == r {
                break;
            }
            if let Some(&gp) = self.parent.get(&p) {
                self.parent.insert(r, gp);
            }
            r = p;
        }
        if r != x {
            self.parent.insert(x, r);
        }
        r
    }
    pub fn union(&mut self, a: K, b: K) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
            self.parent.insert(hi, lo);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_and_keyed_unions() {
        let mut u = UnionFind::new(5);
        u.union(3, 4);
        u.union(4, 1);
        assert_eq!(u.find(3), 1);
        assert_ne!(u.find(0), u.find(1));

        let mut ku = KeyedUnionFind::new();
        ku.union(30u64, 40u64);
        ku.union(40u64, 10u64);
        assert_eq!(ku.find(30), 10);
        assert_eq!(ku.find(99), 99);
    }
}
