//! OBJ writer.

use super::mtl::write_mtl;
use crate::MeshBody;
use std::fmt::Write;

pub struct ObjOutput {
    pub obj: String,
    /// MTL text when a file name was given and some body has a colour.
    pub mtl: Option<String>,
}

/// Write bodies (world space). `mtl_file` is referenced via `mtllib`.
pub fn write(bodies: &[MeshBody], mtl_file: Option<&str>) -> ObjOutput {
    let mut s = String::from("# Exported by CADforALL (units: mm)\n");
    let mut mats: Vec<(String, [f32; 4])> = Vec::new();
    let use_mtl = mtl_file.is_some() && bodies.iter().any(|b| b.color.is_some());
    if let (true, Some(f)) = (use_mtl, mtl_file) {
        let _ = writeln!(s, "mtllib {f}");
    }
    let mut base = 1usize;
    for (bi, b) in bodies.iter().enumerate() {
        let m = b.world_mesh();
        let name: String = b.name.chars().map(|c| if c.is_whitespace() { '_' } else { c }).collect();
        let _ = writeln!(s, "o {}", if name.is_empty() { format!("body{bi}") } else { name });
        for p in &m.positions {
            let _ = writeln!(s, "v {} {} {}", p.x, p.y, p.z);
        }
        if let (true, Some(c)) = (use_mtl, b.color) {
            let mn = format!("mat{bi}");
            let _ = writeln!(s, "usemtl {mn}");
            mats.push((mn, c));
        }
        let mut order: Vec<usize> = (0..m.triangles.len()).collect();
        order.sort_by_key(|&i| m.face_ids.get(i).copied().unwrap_or(0));
        let mut last = None;
        for i in order {
            let t = m.triangles[i];
            if !crate::common::body::valid_triangle(&m, &t) {
                continue;
            }
            let f = m.face_ids.get(i).copied().unwrap_or(0);
            if last != Some(f) {
                let _ = writeln!(s, "g face_{f}");
                last = Some(f);
            }
            let _ = writeln!(s, "f {} {} {}", t[0] as usize + base, t[1] as usize + base, t[2] as usize + base);
        }
        base += m.positions.len();
    }
    ObjOutput { obj: s, mtl: if use_mtl { Some(write_mtl(&mats)) } else { None } }
}
