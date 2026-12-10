//! Watertight tessellation of B-rep faces.
//!
//! Edge samples are computed once per EDGE_CURVE and shared by the adjacent
//! faces (global vertex pool), so the resulting mesh is watertight when the
//! B-rep is. Each face is mapped to its surface parameter space, closed into
//! a polygon domain (handling seams and poles), triangulated with a
//! constrained Delaunay triangulation plus interior refinement points, and
//! mapped back to 3D.

mod cdt;
mod domain;
mod edges;
mod face;
mod grid;

use super::build::Builder;
use super::topology::{face_def, LoopDef};
use crate::common::weld::weld_mesh;
use cad_core::DVec3;
use cad_mesh::Mesh;
use std::collections::HashMap;

/// Tessellation tolerances (mm / radians).
#[derive(Clone, Copy, Debug)]
pub struct Tol {
    pub chord: f64,
    pub angle: f64,
}

/// Shared vertex pool of one solid.
pub struct Pool {
    pub pos: Vec<DVec3>,
    verts: HashMap<u64, u32>,
    edges: HashMap<u64, Vec<u32>>,
}

impl Pool {
    pub fn add(&mut self, p: DVec3) -> u32 {
        self.pos.push(p);
        (self.pos.len() - 1) as u32
    }
}

/// Tessellate faces `(face id, flipped)`; returns the mesh and the number of
/// faces that could not be tessellated.
pub fn tessellate(b: &Builder, faces: &[(u64, bool)], tol: Tol) -> (Mesh, usize) {
    let mut pool = Pool { pos: Vec::new(), verts: HashMap::new(), edges: HashMap::new() };
    let mut mesh = Mesh::default();
    let mut failed = 0;
    for (fi, &(fid, flip)) in faces.iter().enumerate() {
        let tris = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| face_triangles(b, &mut pool, fid, flip, tol)));
        match tris {
            Ok(Some(t)) if !t.is_empty() => {
                mesh.face_ids.extend(std::iter::repeat_n(fi as u32, t.len()));
                mesh.triangles.extend(t);
            }
            _ => failed += 1,
        }
    }
    mesh.positions = pool.pos;
    let diag = {
        let bb = cad_core::BBox3::from_points(mesh.positions.iter().copied());
        bb.diagonal()
    };
    weld_mesh(&mut mesh, (diag * 1e-9).max(1e-12));
    compact(&mut mesh);
    (mesh, failed)
}

fn face_triangles(b: &Builder, pool: &mut Pool, fid: u64, flip: bool, tol: Tol) -> Option<Vec<[u32; 3]>> {
    let fd = face_def(b, fid, flip)?;
    let surface = b.surface(fd.surface.as_ref())?;
    let mut loops: Vec<Vec<u32>> = Vec::new();
    for l in &fd.loops {
        let idx = match l {
            LoopDef::Edges(es) => {
                let mut out: Vec<u32> = Vec::new();
                for &(e, fwd) in es {
                    let s = edges::edge_samples(b, pool, e, tol)?;
                    let it: Box<dyn Iterator<Item = &u32>> = if fwd { Box::new(s.iter()) } else { Box::new(s.iter().rev()) };
                    for &i in it {
                        if out.last() != Some(&i) {
                            out.push(i);
                        }
                    }
                }
                out
            }
            LoopDef::Poly(pts) => pts.iter().map(|p| pool.add(*p)).collect(),
        };
        let mut idx = idx;
        while idx.len() > 1 && idx.first() == idx.last() {
            idx.pop();
        }
        if idx.len() >= 2 {
            loops.push(idx);
        }
    }
    face::tessellate_face(&surface, fd.sense, &loops, pool, tol)
}

/// Drop unreferenced vertices.
fn compact(m: &mut Mesh) {
    let mut map = vec![u32::MAX; m.positions.len()];
    let mut pos = Vec::new();
    for t in &mut m.triangles {
        for v in t.iter_mut() {
            let i = *v as usize;
            if map[i] == u32::MAX {
                map[i] = pos.len() as u32;
                pos.push(m.positions[i]);
            }
            *v = map[i];
        }
    }
    m.positions = pos;
}
