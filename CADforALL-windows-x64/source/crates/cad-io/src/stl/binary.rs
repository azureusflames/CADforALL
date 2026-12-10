//! Binary STL.

use super::SoupBuilder;
use crate::common::body::merge_world;
use crate::common::normals::tri_normal;
use crate::{IoError, MeshBody, Result};
use cad_core::DVec3;

/// A file is binary when its size matches the triangle count in the header.
pub fn is_binary(data: &[u8]) -> bool {
    if data.len() < 84 {
        return false;
    }
    let n = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as u64;
    84 + n * 50 == data.len() as u64
}

fn f32_at(d: &[u8], o: usize) -> f64 {
    f32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]) as f64
}

pub fn read_binary(data: &[u8]) -> Result<MeshBody> {
    if data.len() < 84 {
        return Err(IoError::parse("STL", "file too short for binary header"));
    }
    let declared = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize;
    let available = (data.len() - 84) / 50;
    let n = declared.min(available);
    let mut b = SoupBuilder::new();
    for i in 0..n {
        let o = 84 + i * 50 + 12;
        let v = |k: usize| DVec3::new(f32_at(data, o + k * 12), f32_at(data, o + k * 12 + 4), f32_at(data, o + k * 12 + 8));
        b.push([v(0), v(1), v(2)]);
    }
    let header = String::from_utf8_lossy(&data[..80]);
    let name = header.trim_start_matches("solid").trim_matches(|c: char| c == '\0' || c.is_whitespace());
    Ok(MeshBody::new(if name.is_empty() { "stl" } else { name }, b.finish()))
}

pub fn write_binary(bodies: &[MeshBody]) -> Vec<u8> {
    let m = merge_world(bodies);
    let mut out = Vec::with_capacity(84 + m.triangles.len() * 50);
    let mut header = [b' '; 80];
    let tag = b"binary STL exported by CADforALL";
    header[..tag.len()].copy_from_slice(tag);
    out.extend_from_slice(&header);
    let tris: Vec<_> = m.triangles.iter().filter(|t| crate::common::body::valid_triangle(&m, t)).collect();
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for t in tris {
        let [a, b, c] = t.map(|i| m.positions[i as usize]);
        let n = tri_normal(a, b, c);
        for v in [n, a, b, c] {
            for x in [v.x, v.y, v.z] {
                out.extend_from_slice(&(x as f32).to_le_bytes());
            }
        }
        out.extend_from_slice(&[0, 0]);
    }
    out
}
