//! Vertex welding: build an indexed mesh from triangle soup.

use cad_core::DVec3;
use std::collections::HashMap;

/// Incrementally welds points that are bit-identical (after `-0.0 → 0.0`),
/// or — with a positive tolerance — that fall in the same quantisation cell.
pub struct Welder {
    map: HashMap<[i64; 3], u32>,
    pub positions: Vec<DVec3>,
    inv_cell: f64,
}

impl Welder {
    /// `tol <= 0` welds only exactly equal coordinates.
    pub fn new(tol: f64) -> Self {
        Welder { map: HashMap::new(), positions: Vec::new(), inv_cell: if tol > 0.0 { 1.0 / tol } else { 0.0 } }
    }

    fn key(&self, p: DVec3) -> [i64; 3] {
        if self.inv_cell > 0.0 {
            let q = |v: f64| (v * self.inv_cell).round() as i64;
            [q(p.x), q(p.y), q(p.z)]
        } else {
            let b = |v: f64| (if v == 0.0 { 0.0f64 } else { v }).to_bits() as i64;
            [b(p.x), b(p.y), b(p.z)]
        }
    }

    pub fn add(&mut self, p: DVec3) -> u32 {
        let k = self.key(p);
        if let Some(&i) = self.map.get(&k) {
            return i;
        }
        let i = self.positions.len() as u32;
        self.positions.push(p);
        self.map.insert(k, i);
        i
    }
}

/// Weld a mesh in place with tolerance `tol`, dropping degenerate triangles.
pub fn weld_mesh(m: &mut cad_mesh::Mesh, tol: f64) {
    let mut w = Welder::new(tol);
    let remap: Vec<u32> = m.positions.iter().map(|p| w.add(*p)).collect();
    let mut tris = Vec::with_capacity(m.triangles.len());
    let mut fids = Vec::with_capacity(m.triangles.len());
    for (i, t) in m.triangles.iter().enumerate() {
        let r = [remap[t[0] as usize], remap[t[1] as usize], remap[t[2] as usize]];
        if r[0] != r[1] && r[1] != r[2] && r[0] != r[2] {
            tris.push(r);
            fids.push(m.face_ids.get(i).copied().unwrap_or(0));
        }
    }
    m.positions = w.positions;
    m.triangles = tris;
    m.face_ids = fids;
}
