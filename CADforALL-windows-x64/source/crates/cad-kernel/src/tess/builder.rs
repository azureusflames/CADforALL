//! Collects welded vertices and face-labelled triangles, then assembles a
//! [`Solid`].

use crate::error::KResult;
use crate::solid::{FaceDef, Solid, Welder};
use cad_core::{DVec3, FaceTag};
use cad_geom::Surface;
use cad_mesh::Mesh;

pub struct ShellBuilder {
    welder: Welder,
    triangles: Vec<[u32; 3]>,
    face_ids: Vec<u32>,
    faces: Vec<FaceDef>,
}

impl ShellBuilder {
    /// `weld_tol`: vertices closer than this are merged.
    pub fn new(weld_tol: f64) -> Self {
        ShellBuilder { welder: Welder::new(weld_tol), triangles: Vec::new(), face_ids: Vec::new(), faces: Vec::new() }
    }
    pub fn add_face(&mut self, tag: FaceTag, surface: Surface) -> u32 {
        self.faces.push(FaceDef::new(tag, surface));
        (self.faces.len() - 1) as u32
    }
    pub fn vertex(&mut self, p: DVec3) -> u32 {
        self.welder.add(p)
    }
    pub fn position(&self, v: u32) -> DVec3 {
        self.welder.positions[v as usize]
    }
    /// Add a triangle (skipped if degenerate in index space).
    pub fn tri(&mut self, a: u32, b: u32, c: u32, face: u32) {
        if a != b && b != c && a != c {
            self.triangles.push([a, b, c]);
            self.face_ids.push(face);
        }
    }
    /// Add a quad a-b-c-d (CCW), split along the shorter diagonal.
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32, face: u32) {
        let (pa, pb, pc, pd) = (self.position(a), self.position(b), self.position(c), self.position(d));
        if (pa - pc).length_squared() <= (pb - pd).length_squared() {
            self.tri(a, b, c, face);
            self.tri(a, c, d, face);
        } else {
            self.tri(a, b, d, face);
            self.tri(b, c, d, face);
        }
    }
    pub fn mesh(&self) -> Mesh {
        Mesh { positions: self.welder.positions.clone(), triangles: self.triangles.clone(), face_ids: self.face_ids.clone() }
    }
    /// Assemble the solid (orients outward, derives topology). Marks it exact.
    pub fn finish(self) -> KResult<Solid> {
        let mesh = Mesh { positions: self.welder.positions, triangles: self.triangles, face_ids: self.face_ids };
        let mut s = Solid::from_parts(self.faces, mesh)?;
        s.exact = true;
        Ok(s)
    }
}
