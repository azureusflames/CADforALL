//! Merge coincident vertices (spatial hash with neighbour lookup).

use cad_core::DVec3;
use std::collections::HashMap;

pub(crate) struct Welder {
    tol: f64,
    cells: HashMap<(i64, i64, i64), Vec<u32>>,
    pub positions: Vec<DVec3>,
}

impl Welder {
    pub fn new(tol: f64) -> Self {
        Welder { tol: tol.max(1e-12), cells: HashMap::new(), positions: Vec::new() }
    }
    fn cell(&self, p: DVec3) -> (i64, i64, i64) {
        let s = 1.0 / (self.tol * 4.0);
        ((p.x * s).floor() as i64, (p.y * s).floor() as i64, (p.z * s).floor() as i64)
    }
    /// Index of an existing vertex within `tol` of `p`, or a new one.
    pub fn add(&mut self, p: DVec3) -> u32 {
        let (cx, cy, cz) = self.cell(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = self.cells.get(&(cx + dx, cy + dy, cz + dz)) {
                        for &i in list {
                            if (self.positions[i as usize] - p).length() <= self.tol {
                                return i;
                            }
                        }
                    }
                }
            }
        }
        let i = self.positions.len() as u32;
        self.positions.push(p);
        self.cells.entry((cx, cy, cz)).or_default().push(i);
        i
    }
}

/// Weld a triangle soup / indexed mesh: returns new positions and remapped
/// triangles with degenerate (repeated-index) triangles removed, plus the
/// indices of the kept triangles.
pub(crate) fn weld_mesh(positions: &[DVec3], tris: &[[u32; 3]], tol: f64) -> (Vec<DVec3>, Vec<[u32; 3]>, Vec<usize>) {
    let mut w = Welder::new(tol);
    let map: Vec<u32> = positions.iter().map(|p| w.add(*p)).collect();
    let mut out = Vec::with_capacity(tris.len());
    let mut kept = Vec::with_capacity(tris.len());
    for (i, t) in tris.iter().enumerate() {
        let n = [map[t[0] as usize], map[t[1] as usize], map[t[2] as usize]];
        if n[0] != n[1] && n[1] != n[2] && n[0] != n[2] {
            out.push(n);
            kept.push(i);
        }
    }
    // Compact: drop unreferenced vertices.
    let mut remap = vec![u32::MAX; w.positions.len()];
    let mut pos = Vec::with_capacity(w.positions.len());
    for t in &mut out {
        for v in t.iter_mut() {
            if remap[*v as usize] == u32::MAX {
                remap[*v as usize] = pos.len() as u32;
                pos.push(w.positions[*v as usize]);
            }
            *v = remap[*v as usize];
        }
    }
    (pos, out, kept)
}
