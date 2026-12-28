//! ASCII STL.

use super::SoupBuilder;
use crate::common::normals::tri_normal;
use crate::{IoError, MeshBody, Result};
use cad_core::DVec3;
use std::fmt::Write;

/// Parse an ASCII STL with one or more `solid ... endsolid` blocks.
pub fn read_ascii(text: &str) -> Result<Vec<MeshBody>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut bodies = Vec::new();
    let mut cur: Option<(String, SoupBuilder)> = None;
    let mut verts: Vec<DVec3> = Vec::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("solid") => {
                if let Some((n, b)) = cur.take() {
                    bodies.push(MeshBody::new(n, b.finish()));
                }
                let name = it.collect::<Vec<_>>().join(" ");
                cur = Some((if name.is_empty() { format!("solid{}", bodies.len()) } else { name }, SoupBuilder::new()));
            }
            Some("vertex") => {
                let c: Vec<f64> = it.take(3).filter_map(|s| s.parse().ok()).collect();
                if c.len() != 3 {
                    return Err(IoError::parse("STL", format!("bad vertex line: {line}")));
                }
                verts.push(DVec3::new(c[0], c[1], c[2]));
            }
            Some("endloop") => {
                if cur.is_none() {
                    cur = Some(("solid".into(), SoupBuilder::new()));
                }
                if let Some((_, b)) = cur.as_mut() {
                    // Polygon loops are fanned.
                    for k in 1..verts.len().saturating_sub(1) {
                        b.push([verts[0], verts[k], verts[k + 1]]);
                    }
                }
                verts.clear();
            }
            Some("endsolid") => {
                if let Some((n, b)) = cur.take() {
                    bodies.push(MeshBody::new(n, b.finish()));
                }
            }
            _ => {}
        }
    }
    if let Some((n, b)) = cur.take() {
        bodies.push(MeshBody::new(n, b.finish()));
    }
    if bodies.is_empty() {
        return Err(IoError::parse("STL", "no solid found"));
    }
    Ok(bodies)
}

/// Write each body as its own `solid` block (world coordinates).
pub fn write_ascii(bodies: &[MeshBody]) -> String {
    let mut s = String::new();
    for (bi, body) in bodies.iter().enumerate() {
        let m = body.world_mesh();
        let name = sanitize(&body.name, bi);
        let _ = writeln!(s, "solid {name}");
        for t in m.triangles.iter().filter(|t| crate::common::body::valid_triangle(&m, t)) {
            let [a, b, c] = t.map(|i| m.positions[i as usize]);
            let n = tri_normal(a, b, c);
            let _ = writeln!(s, "  facet normal {:e} {:e} {:e}\n    outer loop", n.x, n.y, n.z);
            for v in [a, b, c] {
                let _ = writeln!(s, "      vertex {:e} {:e} {:e}", v.x as f32, v.y as f32, v.z as f32);
            }
            s.push_str("    endloop\n  endfacet\n");
        }
        let _ = writeln!(s, "endsolid {name}");
    }
    s
}

fn sanitize(name: &str, i: usize) -> String {
    let n: String = name.chars().map(|c| if c.is_whitespace() { '_' } else { c }).collect();
    if n.is_empty() { format!("body{i}") } else { n }
}
