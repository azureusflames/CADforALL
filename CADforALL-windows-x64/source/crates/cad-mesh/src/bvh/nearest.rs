//! Nearest-item search (branch and bound on box distance).

use super::Bvh;
use cad_core::{BBox3, DVec3};

fn box_dist2(b: &BBox3, p: DVec3) -> f64 {
    let d = (b.min - p).max(p - b.max).max(DVec3::ZERO);
    d.length_squared()
}

impl Bvh {
    /// Finds the item minimising `dist2(item)` (squared distance to `p`,
    /// computed by the caller). Returns (item, squared distance).
    pub fn nearest(&self, p: DVec3, mut dist2: impl FnMut(u32) -> f64) -> Option<(u32, f64)> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut best: Option<(u32, f64)> = None;
        let mut bd = f64::INFINITY;
        let mut stack = vec![(0u32, box_dist2(&self.nodes[0].bbox, p))];
        while let Some((ni, d)) = stack.pop() {
            if d > bd {
                continue;
            }
            let n = &self.nodes[ni as usize];
            if n.count > 0 {
                for &it in &self.items[n.start as usize..(n.start + n.count) as usize] {
                    if box_dist2(&self.boxes[it as usize], p) > bd {
                        continue;
                    }
                    let di = dist2(it);
                    if di < bd {
                        bd = di;
                        best = Some((it, di));
                    }
                }
            } else {
                let (l, r) = (n.start, n.start + 1);
                let dl = box_dist2(&self.nodes[l as usize].bbox, p);
                let dr = box_dist2(&self.nodes[r as usize].bbox, p);
                if dl <= dr {
                    stack.push((r, dr));
                    stack.push((l, dl));
                } else {
                    stack.push((l, dl));
                    stack.push((r, dr));
                }
            }
        }
        best
    }
}
