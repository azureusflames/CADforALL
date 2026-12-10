//! OBJ parser.

use super::{GroupMode, ObjReadOptions};
use crate::{IoError, MeshBody, Result};
use cad_core::DVec3;
use cad_mesh::Mesh;
use std::collections::HashMap;

struct Building {
    name: String,
    mesh: Mesh,
    /// global vertex index → local index
    map: HashMap<usize, u32>,
    face_id: u32,
    used_face_id: bool,
    color: Option<[f32; 4]>,
}

impl Building {
    fn new(name: &str) -> Self {
        Building { name: name.into(), mesh: Mesh::default(), map: HashMap::new(), face_id: 0, used_face_id: false, color: None }
    }
    fn local(&mut self, gi: usize, verts: &[DVec3]) -> u32 {
        *self.map.entry(gi).or_insert_with(|| {
            self.mesh.positions.push(verts[gi]);
            (self.mesh.positions.len() - 1) as u32
        })
    }
    fn next_group(&mut self) {
        if self.used_face_id {
            self.face_id += 1;
            self.used_face_id = false;
        }
    }
}

fn resolve(tok: &str, nverts: usize) -> Result<usize> {
    let s = tok.split('/').next().unwrap_or("");
    let i: i64 = s.parse().map_err(|_| IoError::parse("OBJ", format!("bad face index '{tok}'")))?;
    let idx = if i < 0 { nverts as i64 + i } else { i - 1 };
    if idx < 0 || idx as usize >= nverts {
        return Err(IoError::parse("OBJ", format!("face index {i} out of range")));
    }
    Ok(idx as usize)
}

/// Parse OBJ text into bodies.
pub fn read(text: &str, opts: &ObjReadOptions) -> Result<Vec<MeshBody>> {
    let mut verts: Vec<DVec3> = Vec::new();
    let mut done: Vec<Building> = Vec::new();
    let mut cur = Building::new("obj");
    let mut color: Option<[f32; 4]> = None;
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        let mut it = line.split_whitespace();
        let Some(kw) = it.next() else { continue };
        match kw {
            "v" => {
                let c: Vec<f64> = it.take(3).filter_map(|s| s.parse().ok()).collect();
                if c.len() < 3 {
                    return Err(IoError::parse("OBJ", format!("bad vertex '{line}'")));
                }
                verts.push(DVec3::new(c[0], c[1], c[2]));
            }
            "f" => {
                let idx = it.map(|t| resolve(t, verts.len())).collect::<Result<Vec<_>>>()?;
                let loc: Vec<u32> = idx.iter().map(|&g| cur.local(g, &verts)).collect();
                for k in 1..loc.len().saturating_sub(1) {
                    let t = [loc[0], loc[k], loc[k + 1]];
                    if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
                        cur.mesh.triangles.push(t);
                        cur.mesh.face_ids.push(cur.face_id);
                        cur.used_face_id = true;
                    }
                }
                if cur.color.is_none() {
                    cur.color = color;
                }
            }
            "o" | "g" => {
                let name = it.collect::<Vec<_>>().join(" ");
                let new_body = match opts.group_mode {
                    GroupMode::ObjectsAndFaceIds => kw == "o",
                    GroupMode::GroupsAsObjects => true,
                    GroupMode::SingleBody => false,
                };
                if new_body {
                    let prev = std::mem::replace(&mut cur, Building::new(if name.is_empty() { "obj" } else { &name }));
                    if !prev.mesh.triangles.is_empty() {
                        done.push(prev);
                    }
                } else {
                    cur.next_group();
                }
            }
            "usemtl" => {
                let name = it.collect::<Vec<_>>().join(" ");
                color = opts.materials.get(&name).copied();
                cur.next_group();
            }
            _ => {}
        }
    }
    if !cur.mesh.triangles.is_empty() {
        done.push(cur);
    }
    Ok(done
        .into_iter()
        .map(|b| MeshBody { color: b.color, ..MeshBody::new(b.name, b.mesh) })
        .collect())
}
