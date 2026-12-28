//! Merge coincident vertices (spatial hash via `cad_core::PointGrid3`).

use cad_core::{DVec3, PointGrid3};

pub(crate) struct Welder {
    grid: PointGrid3,
    pub positions: Vec<DVec3>,
}

impl Welder {
    pub fn new(tol: f64) -> Self {
        Welder { grid: PointGrid3::new(tol.max(1e-12)), positions: Vec::new() }
    }
    /// Index of an existing vertex within `tol` of `p`, or a new one.
    pub fn add(&mut self, p: DVec3) -> u32 {
        self.grid.find_or_insert(&mut self.positions, p)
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
