//! Test helpers: simple source bodies.

use cad_drawing::SourceBody;
use cad_mesh::Mesh;
use cad_core::DVec3;

/// Box [0,sx]×[0,sy]×[0,sz], one face id per side.
pub fn box_body(sx: f64, sy: f64, sz: f64) -> SourceBody {
    let p = |i: usize| DVec3::new(if i & 1 == 0 { 0.0 } else { sx }, if i & 2 == 0 { 0.0 } else { sy }, if i & 4 == 0 { 0.0 } else { sz });
    let positions = (0..8).map(p).collect();
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut triangles = Vec::new();
    let mut face_ids = Vec::new();
    for (f, q) in quads.iter().enumerate() {
        triangles.push([q[0], q[1], q[2]]);
        triangles.push([q[0], q[2], q[3]]);
        face_ids.extend([f as u32, f as u32]);
    }
    SourceBody::new(Mesh { positions, triangles, face_ids })
}
