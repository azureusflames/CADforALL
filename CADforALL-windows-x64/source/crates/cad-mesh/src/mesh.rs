//! Basic mesh container.

use cad_core::{BBox3, DMat4, DVec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    pub positions: Vec<DVec3>,
    /// Counter-clockwise (outward facing) triangles.
    pub triangles: Vec<[u32; 3]>,
    /// One entry per triangle. Opaque id preserved by all operations.
    pub face_ids: Vec<u32>,
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }
    pub fn bbox(&self) -> BBox3 {
        BBox3::from_points(self.positions.iter().copied())
    }
    pub fn triangle(&self, i: usize) -> [DVec3; 3] {
        let t = self.triangles[i];
        [self.positions[t[0] as usize], self.positions[t[1] as usize], self.positions[t[2] as usize]]
    }
    /// Append another mesh (indices are offset).
    pub fn append(&mut self, other: &Mesh) {
        self.append_with_face_offset(other, 0);
    }
    /// Append another mesh, adding `face_offset` to each appended face id
    /// (and padding missing `face_ids` so indices stay aligned with `triangles`).
    pub fn append_with_face_offset(&mut self, other: &Mesh, face_offset: u32) {
        let prev_tris = self.triangles.len();
        let off = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.triangles.extend(other.triangles.iter().map(|t| [t[0] + off, t[1] + off, t[2] + off]));
        if self.face_ids.is_empty() && other.face_ids.is_empty() && face_offset == 0 {
            return;
        }
        if self.face_ids.len() < prev_tris {
            self.face_ids.resize(prev_tris, 0);
        }
        for i in 0..other.triangles.len() {
            self.face_ids.push(other.face_ids.get(i).copied().unwrap_or(0).saturating_add(face_offset));
        }
    }
    pub fn transform(&mut self, m: &DMat4) {
        for p in &mut self.positions {
            *p = m.transform_point3(*p);
        }
        if m.determinant() < 0.0 {
            for t in &mut self.triangles {
                t.swap(1, 2);
            }
        }
    }
    pub fn transformed(&self, m: &DMat4) -> Mesh {
        let mut c = self.clone();
        c.transform(m);
        c
    }
    /// Signed volume (positive for outward-oriented closed meshes).
    pub fn volume(&self) -> f64 {
        (0..self.triangles.len())
            .map(|i| {
                let [a, b, c] = self.triangle(i);
                a.dot(b.cross(c))
            })
            .sum::<f64>()
            / 6.0
    }
    pub fn area(&self) -> f64 {
        (0..self.triangles.len())
            .map(|i| {
                let [a, b, c] = self.triangle(i);
                (b - a).cross(c - a).length() * 0.5
            })
            .sum()
    }
}
