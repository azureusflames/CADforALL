//! 3D spatial cell-hash grid (`PointGrid3`) for tolerance-bounded point lookup and welding.

use crate::math::DVec3;
use std::collections::HashMap;

/// Spatial hash grid over 3D points for `O(1)` expected 27-neighbour distance queries.
#[derive(Clone, Debug)]
pub struct PointGrid3 {
    inv_cell: f64,
    tol2: f64,
    cells: HashMap<(i64, i64, i64), Vec<u32>>,
    overflow: Vec<u32>,
}

impl Default for PointGrid3 {
    fn default() -> Self {
        Self::new(0.0)
    }
}

impl PointGrid3 {
    /// Build an empty spatial grid for queries within Euclidean radius `tol`.
    pub fn new(tol: f64) -> Self {
        let eff_tol = if tol.is_finite() { tol.max(0.0) } else { 0.0 };
        let cell = if eff_tol > 0.0 { eff_tol * 2.0 } else { 1.0 };
        PointGrid3 { inv_cell: 1.0 / cell, tol2: eff_tol * eff_tol, cells: HashMap::new(), overflow: Vec::new() }
    }

    #[inline]
    fn checked_cell(&self, p: DVec3) -> Option<(i64, i64, i64)> {
        if !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
            return None;
        }
        let lim = (i64::MAX - 2) as f64;
        let (sx, sy, sz) = ((p.x * self.inv_cell).floor(), (p.y * self.inv_cell).floor(), (p.z * self.inv_cell).floor());
        if !(sx.is_finite() && sy.is_finite() && sz.is_finite())
            || sx.abs() >= lim
            || sy.abs() >= lim
            || sz.abs() >= lim
        {
            return None;
        }
        Some((sx as i64, sy as i64, sz as i64))
    }

    #[inline]
    pub fn cell(&self, p: DVec3) -> (i64, i64, i64) {
        self.checked_cell(p).unwrap_or((0, 0, 0))
    }

    /// Return the first registered point id in `pts` within `tol` of `p`.
    pub fn find_near(&self, pts: &[DVec3], p: DVec3) -> Option<u32> {
        if !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
            return None;
        }
        if let Some((cx, cy, cz)) = self.checked_cell(p) {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        let (Some(nx), Some(ny), Some(nz)) = (cx.checked_add(dx), cy.checked_add(dy), cz.checked_add(dz)) else {
                            continue;
                        };
                        if let Some(list) = self.cells.get(&(nx, ny, nz)) {
                            for &i in list {
                                if (pts[i as usize] - p).length_squared() <= self.tol2 {
                                    return Some(i);
                                }
                            }
                        }
                    }
                }
            }
        }
        self.overflow.iter().copied().find(|&i| (pts[i as usize] - p).length_squared() <= self.tol2)
    }

    /// Register point `id` (located at `p`) into its cell.
    #[inline]
    pub fn insert(&mut self, p: DVec3, id: u32) {
        if let Some(c) = self.checked_cell(p) {
            self.cells.entry(c).or_default().push(id);
        } else {
            self.overflow.push(id);
        }
    }

    /// Find an existing point within `tol` of `p`, or append `p` to `pts` and register it.
    pub fn find_or_insert(&mut self, pts: &mut Vec<DVec3>, p: DVec3) -> u32 {
        if let Some(i) = self.find_near(pts, p) {
            return i;
        }
        let id = pts.len() as u32;
        pts.push(p);
        self.insert(p, id);
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_large_and_non_finite_coords_without_overflow() {
        let mut g = PointGrid3::new(1e-12);
        let mut pts = Vec::new();
        let big = DVec3::new(1e9, -1e9, 1e9);
        let i0 = g.find_or_insert(&mut pts, big);
        let i1 = g.find_or_insert(&mut pts, big + DVec3::new(1e-13, 0.0, 0.0));
        assert_eq!(i0, i1);
        let inf = DVec3::new(f64::INFINITY, 0.0, 0.0);
        let _ = g.find_or_insert(&mut pts, inf);
        let def = PointGrid3::default();
        assert!(def.inv_cell > 0.0);
    }
}
