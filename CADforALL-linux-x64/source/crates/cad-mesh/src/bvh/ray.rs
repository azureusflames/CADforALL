//! Ray traversal.

use super::Bvh;
use cad_core::{BBox3, DVec3};

/// Slab test; returns the entry distance if the ray hits the box within `tmax`.
pub(crate) fn ray_box(orig: DVec3, inv: DVec3, b: &BBox3, tmax: f64) -> Option<f64> {
    let mut t0 = 0.0f64;
    let mut t1 = tmax;
    for k in 0..3 {
        let (mut a, mut c) = ((b.min[k] - orig[k]) * inv[k], (b.max[k] - orig[k]) * inv[k]);
        if a.is_nan() || c.is_nan() {
            // Ray parallel to slab and origin exactly on its boundary.
            if orig[k] < b.min[k] || orig[k] > b.max[k] {
                return None;
            }
            continue;
        }
        if a > c {
            std::mem::swap(&mut a, &mut c);
        }
        t0 = t0.max(a);
        t1 = t1.min(c);
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

impl Bvh {
    /// Closest-hit traversal. `hit(item, current_tmax)` returns the hit
    /// distance for that item (if any, and below `current_tmax`).
    /// Returns (item, t) of the closest hit.
    pub fn ray_cast(
        &self,
        orig: DVec3,
        dir: DVec3,
        tmax: f64,
        mut hit: impl FnMut(u32, f64) -> Option<f64>,
    ) -> Option<(u32, f64)> {
        let mut best: Option<(u32, f64)> = None;
        let mut tbest = tmax;
        self.ray_visit(orig, dir, tmax, |it, _| {
            if let Some(t) = hit(it, tbest)
                && t < tbest {
                    tbest = t;
                    best = Some((it, t));
                }
            tbest
        });
        best
    }

    /// Visits every item whose box the ray touches; the callback returns the
    /// (possibly shrunk) maximum distance still of interest.
    pub fn ray_visit(&self, orig: DVec3, dir: DVec3, tmax: f64, mut f: impl FnMut(u32, f64) -> f64) {
        if self.nodes.is_empty() {
            return;
        }
        let inv = DVec3::ONE / dir;
        let mut tlim = tmax;
        let mut stack = vec![0u32];
        while let Some(ni) = stack.pop() {
            let n = &self.nodes[ni as usize];
            if ray_box(orig, inv, &n.bbox, tlim).is_none() {
                continue;
            }
            if n.count > 0 {
                for &it in &self.items[n.start as usize..(n.start + n.count) as usize] {
                    if ray_box(orig, inv, &self.boxes[it as usize], tlim).is_some() {
                        tlim = f(it, tlim).min(tlim);
                    }
                }
            } else {
                let (l, r) = (n.start, n.start + 1);
                let dl = ray_box(orig, inv, &self.nodes[l as usize].bbox, tlim);
                let dr = ray_box(orig, inv, &self.nodes[r as usize].bbox, tlim);
                match (dl, dr) {
                    (Some(a), Some(b)) => {
                        // Push farther first so the nearer is processed first.
                        if a <= b {
                            stack.push(r);
                            stack.push(l);
                        } else {
                            stack.push(l);
                            stack.push(r);
                        }
                    }
                    (Some(_), None) => stack.push(l),
                    (None, Some(_)) => stack.push(r),
                    (None, None) => {}
                }
            }
        }
    }
}
