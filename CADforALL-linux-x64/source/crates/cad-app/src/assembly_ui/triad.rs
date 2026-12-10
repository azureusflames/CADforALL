//! Mate connector triads as small coloured meshes (x red, y green, z blue)
//! plus an origin sphere-ish octahedron.

use cad_assembly::Frame;
use cad_core::DVec3;
use cad_mesh::Mesh;
use egui::Color32;
use std::collections::HashMap;

/// Face ids used inside a triad body.
pub const FACE_X: u32 = 0;
pub const FACE_Y: u32 = 1;
pub const FACE_Z: u32 = 2;
pub const FACE_ORIGIN: u32 = 3;

/// Append a square-section prism from `a` to `b` with half width `w`.
fn push_bar(m: &mut Mesh, a: DVec3, b: DVec3, w: f64, face: u32) {
    let d = (b - a).normalize_or_zero();
    let u = cad_core::any_perpendicular(d).normalize() * w;
    let v = d.cross(u).normalize() * w;
    let ring = |c: DVec3| [c + u + v, c - u + v, c - u - v, c + u - v];
    let (ra, rb) = (ring(a), ring(b));
    let base = m.positions.len() as u32;
    m.positions.extend(ra);
    m.positions.extend(rb);
    for k in 0..4u32 {
        let k1 = (k + 1) % 4;
        m.triangles.push([base + k, base + k1, base + 4 + k1]);
        m.triangles.push([base + k, base + 4 + k1, base + 4 + k]);
        m.face_ids.extend([face, face]);
    }
    // caps
    m.triangles.push([base, base + 2, base + 1]);
    m.triangles.push([base, base + 3, base + 2]);
    m.triangles.push([base + 4, base + 5, base + 6]);
    m.triangles.push([base + 4, base + 6, base + 7]);
    m.face_ids.extend([face; 4]);
}

fn push_octahedron(m: &mut Mesh, c: DVec3, r: f64, face: u32) {
    let base = m.positions.len() as u32;
    m.positions.extend([c + DVec3::X * r, c - DVec3::X * r, c + DVec3::Y * r, c - DVec3::Y * r, c + DVec3::Z * r, c - DVec3::Z * r]);
    let t = [[0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4], [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5]];
    for tri in t {
        m.triangles.push(tri.map(|i| base + i));
        m.face_ids.push(face);
    }
}

/// Triad mesh in world coordinates for `frame`, axis length `size`.
pub fn triad_mesh(frame: &Frame, size: f64) -> Mesh {
    let mut m = Mesh::default();
    let w = size * 0.04;
    let o = frame.origin;
    push_bar(&mut m, o, o + frame.x * size, w, FACE_X);
    push_bar(&mut m, o, o + frame.y() * size, w, FACE_Y);
    push_bar(&mut m, o, o + frame.z * size * 1.3, w * 1.4, FACE_Z);
    push_octahedron(&mut m, o, w * 3.0, FACE_ORIGIN);
    m
}

/// Per-face colours of a triad.
pub fn triad_colors(x: Color32, y: Color32, z: Color32, origin: Color32) -> HashMap<u32, Color32> {
    HashMap::from([(FACE_X, x), (FACE_Y, y), (FACE_Z, z), (FACE_ORIGIN, origin)])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn triad_is_consistent() {
        let m = triad_mesh(&Frame::default(), 10.0);
        assert_eq!(m.triangles.len(), m.face_ids.len());
        assert!(m.triangles.iter().flatten().all(|i| (*i as usize) < m.positions.len()));
        let zmax = m.positions.iter().map(|p| p.z).fold(f64::MIN, f64::max);
        assert!((zmax - 13.0).abs() < 1.0);
    }
}
