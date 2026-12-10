//! Simultaneous traversal of two trees: all overlapping item pairs.

use super::Bvh;

impl Bvh {
    /// All pairs (item of self, item of other) whose boxes intersect,
    /// sorted for determinism.
    pub fn overlapping_pairs(&self, other: &Bvh) -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        if self.nodes.is_empty() || other.nodes.is_empty() {
            return out;
        }
        let mut stack = vec![(0u32, 0u32)];
        while let Some((a, b)) = stack.pop() {
            let na = &self.nodes[a as usize];
            let nb = &other.nodes[b as usize];
            if !na.bbox.intersects(&nb.bbox) {
                continue;
            }
            match (na.count > 0, nb.count > 0) {
                (true, true) => {
                    for &ia in &self.items[na.start as usize..(na.start + na.count) as usize] {
                        let ba = &self.boxes[ia as usize];
                        for &ib in &other.items[nb.start as usize..(nb.start + nb.count) as usize] {
                            if ba.intersects(&other.boxes[ib as usize]) {
                                out.push((ia, ib));
                            }
                        }
                    }
                }
                (true, false) => {
                    stack.push((a, nb.start));
                    stack.push((a, nb.start + 1));
                }
                (false, true) => {
                    stack.push((na.start, b));
                    stack.push((na.start + 1, b));
                }
                (false, false) => {
                    // Descend the larger node.
                    if na.bbox.diagonal() >= nb.bbox.diagonal() {
                        stack.push((na.start, b));
                        stack.push((na.start + 1, b));
                    } else {
                        stack.push((a, nb.start));
                        stack.push((a, nb.start + 1));
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::{BBox3, DVec3};

    #[test]
    fn pairs_match_brute_force() {
        let mk = |off: f64, n: usize| -> Vec<BBox3> {
            (0..n)
                .map(|i| {
                    let p = DVec3::new(i as f64 * 0.7 + off, (i * 13 % 5) as f64, (i % 3) as f64);
                    BBox3 { min: p, max: p + DVec3::splat(1.0) }
                })
                .collect()
        };
        let (a, b) = (mk(0.0, 40), mk(0.3, 33));
        let got = Bvh::build(a.clone()).overlapping_pairs(&Bvh::build(b.clone()));
        let mut want = Vec::new();
        for (i, ba) in a.iter().enumerate() {
            for (j, bb) in b.iter().enumerate() {
                if ba.intersects(bb) {
                    want.push((i as u32, j as u32));
                }
            }
        }
        assert_eq!(got, want);
    }
}
