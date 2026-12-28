//! glTF / GLB reader.

use super::accessor::read_accessor;
use crate::common::base64;
use crate::common::weld::weld_mesh;
use crate::{IoError, MeshBody, Result};
use cad_core::{DMat4, DQuat, DVec3};
use cad_mesh::Mesh;
use serde_json::Value;

fn err(msg: impl Into<String>) -> IoError {
    IoError::parse("glTF", msg)
}

/// Read a binary `.glb`.
pub fn read_glb(data: &[u8]) -> Result<Vec<MeshBody>> {
    if data.len() < 20 || !data.starts_with(b"glTF") {
        return Err(err("not a GLB file"));
    }
    let u32_at = |o: usize| -> Option<usize> { data.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize) };
    let mut off = 12;
    let (mut json, mut bin): (Option<&[u8]>, Option<Vec<u8>>) = (None, None);
    while let (Some(len), Some(kind)) = (u32_at(off), data.get(off + 4..off + 8)) {
        let next_off = off.checked_add(8).and_then(|x| x.checked_add(len)).ok_or_else(|| err("truncated chunk"))?;
        let chunk = data.get(off + 8..next_off).ok_or_else(|| err("truncated chunk"))?;
        match kind {
            b"JSON" => json = Some(chunk),
            b"BIN\0" => bin = Some(chunk.to_vec()),
            _ => {}
        }
        off = next_off;
    }
    let json = json.ok_or_else(|| err("missing JSON chunk"))?;
    let doc: Value = serde_json::from_slice(json)?;
    let bufs = load_buffers(&doc, &mut |i, uri| if i == 0 && uri.is_none() { bin.take() } else { None })?;
    read_doc(&doc, &bufs)
}

/// Read a JSON `.gltf`. `resolve` loads external URIs (return None to refuse).
pub fn read_gltf(text: &str, resolve: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Vec<MeshBody>> {
    let doc: Value = serde_json::from_str(text)?;
    let bufs = load_buffers(&doc, &mut |_, uri| uri.and_then(resolve))?;
    read_doc(&doc, &bufs)
}

/// Loader for buffers without a data URI: (buffer index, uri) → bytes.
type BufferLoader<'a> = dyn FnMut(usize, Option<&str>) -> Option<Vec<u8>> + 'a;

fn load_buffers(doc: &Value, ext: &mut BufferLoader) -> Result<Vec<Vec<u8>>> {
    let mut out = Vec::new();
    for (i, b) in doc["buffers"].as_array().map(|a| a.as_slice()).unwrap_or(&[]).iter().enumerate() {
        let uri = b["uri"].as_str();
        let data = match uri {
            Some(u) if u.starts_with("data:") => {
                let payload = u.split_once(',').map(|x| x.1).ok_or_else(|| err("bad data uri"))?;
                base64::decode(payload).ok_or_else(|| err("bad base64"))?
            }
            _ => ext(i, uri).ok_or_else(|| err(format!("cannot load buffer {i}")))?,
        };
        out.push(data);
    }
    Ok(out)
}

fn local_matrix(n: &Value) -> DMat4 {
    if let Some(m) = n["matrix"].as_array() {
        let v: Vec<f64> = m.iter().filter_map(|x| x.as_f64()).collect();
        if v.len() == 16 {
            return DMat4::from_cols_slice(&v);
        }
    }
    let vec3 = |k: &str, d: f64| {
        let a: Vec<f64> = n[k].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
        if a.len() == 3 { DVec3::new(a[0], a[1], a[2]) } else { DVec3::splat(d) }
    };
    let r: Vec<f64> = n["rotation"].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
    let q = if r.len() == 4 { DQuat::from_xyzw(r[0], r[1], r[2], r[3]).normalize() } else { DQuat::IDENTITY };
    let q = if q.is_finite() { q } else { DQuat::IDENTITY };
    DMat4::from_scale_rotation_translation(vec3("scale", 1.0), q, vec3("translation", 0.0))
}

fn triangles_from(mode: u64, idx: &[u32]) -> Vec<[u32; 3]> {
    match mode {
        5 => (2..idx.len()).map(|i| if i % 2 == 0 { [idx[i - 2], idx[i - 1], idx[i]] } else { [idx[i - 1], idx[i - 2], idx[i]] }).collect(),
        6 => (2..idx.len()).map(|i| [idx[0], idx[i - 1], idx[i]]).collect(),
        _ => idx.as_chunks::<3>().0.iter().map(|c| [c[0], c[1], c[2]]).collect(),
    }
}

fn mesh_body(doc: &Value, bufs: &[Vec<u8>], mi: usize, world: DMat4, name: String) -> Result<Option<MeshBody>> {
    let m = doc["meshes"].get(mi).ok_or_else(|| err("mesh missing"))?;
    let mut mesh = Mesh::default();
    let mut color = None;
    let tf = super::gltf_to_cad() * world;
    for (pi, p) in m["primitives"].as_array().map(|a| a.as_slice()).unwrap_or(&[]).iter().enumerate() {
        let mode = p["mode"].as_u64().unwrap_or(4);
        if !matches!(mode, 4..=6) {
            continue;
        }
        let Some(pa) = p["attributes"]["POSITION"].as_u64() else { continue };
        let (pos, nc) = read_accessor(doc, bufs, pa as usize)?;
        if nc != 3 {
            return Err(err("POSITION must be VEC3"));
        }
        let nv = pos.len() / 3;
        let idx: Vec<u32> = match p["indices"].as_u64() {
            Some(ia) => {
                let ia_usize = usize::try_from(ia).map_err(|_| err("index accessor missing"))?;
                let ct = doc["accessors"].get(ia_usize).and_then(|a| a["componentType"].as_u64()).unwrap_or(0);
                if !matches!(ct, 5121 | 5123 | 5125) {
                    return Err(err("index componentType must be unsigned integer"));
                }
                let (vals, inc) = read_accessor(doc, bufs, ia_usize)?;
                if inc != 1 {
                    return Err(err("index accessor must be SCALAR"));
                }
                let mut out = Vec::with_capacity(vals.len());
                for &x in &vals {
                    if !x.is_finite() || x < 0.0 || (x as usize) >= nv {
                        return Err(err("index out of range"));
                    }
                    out.push(x as u32);
                }
                out
            }
            None => (0..u32::try_from(nv).map_err(|_| err("too many vertices"))?).collect(),
        };
        let total_verts = mesh.positions.len().checked_add(nv).ok_or_else(|| err("too many vertices"))?;
        let _ = u32::try_from(total_verts).map_err(|_| err("too many vertices"))?;
        let off = mesh.positions.len() as u32;
        mesh.positions.extend(pos.as_chunks::<3>().0.iter().map(|c| tf.transform_point3(DVec3::new(c[0], c[1], c[2]))));
        for t in triangles_from(mode, &idx) {
            let t = if tf.determinant() < 0.0 { [t[0], t[2], t[1]] } else { t };
            mesh.triangles.push([t[0] + off, t[1] + off, t[2] + off]);
            mesh.face_ids.push(pi as u32);
        }
        if color.is_none()
            && let Some(mat) = p["material"].as_u64().and_then(|i| doc["materials"].get(i as usize)) {
                let c: Vec<f32> = mat["pbrMetallicRoughness"]["baseColorFactor"].as_array()
                    .map(|a| a.iter().filter_map(|x| x.as_f64().map(|v| v as f32)).collect()).unwrap_or_default();
                color = Some(if c.len() == 4 { [c[0], c[1], c[2], c[3]] } else { [1.0; 4] });
            }
    }
    if mesh.triangles.is_empty() {
        return Ok(None);
    }
    weld_mesh(&mut mesh, 0.0);
    Ok(Some(MeshBody { color, ..MeshBody::new(name, mesh) }))
}

fn read_doc(doc: &Value, bufs: &[Vec<u8>]) -> Result<Vec<MeshBody>> {
    let nodes = doc["nodes"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
    let roots: Vec<usize> = match doc["scenes"].get(doc["scene"].as_u64().unwrap_or(0) as usize) {
        Some(s) => s["nodes"].as_array().map(|a| a.iter().filter_map(|v| v.as_u64().map(|x| x as usize)).collect()).unwrap_or_default(),
        None => {
            let mut is_child = vec![false; nodes.len()];
            for n in nodes {
                for c in n["children"].as_array().into_iter().flatten().filter_map(|v| v.as_u64()) {
                    if let Some(f) = is_child.get_mut(c as usize) { *f = true; }
                }
            }
            (0..nodes.len()).filter(|&i| !is_child[i]).collect()
        }
    };
    let mut out = Vec::new();
    let mut stack: Vec<(usize, DMat4, usize)> = roots.into_iter().map(|r| (r, DMat4::IDENTITY, 0)).collect();
    let mut visits = 0usize;
    while let Some((ni, parent, depth)) = stack.pop() {
        visits += 1;
        if depth > 64 || visits > 1_000_000 {
            return Err(err("node hierarchy too deep or cyclic"));
        }
        let Some(n) = nodes.get(ni) else { return Err(err("node missing")) };
        let world = parent * local_matrix(n);
        if let Some(mi) = n["mesh"].as_u64() {
            let name = n["name"].as_str().or_else(|| doc["meshes"][mi as usize]["name"].as_str())
                .map(String::from).unwrap_or_else(|| format!("mesh{mi}"));
            if let Some(b) = mesh_body(doc, bufs, mi as usize, world, name)? {
                out.push(b);
            }
        }
        for c in n["children"].as_array().into_iter().flatten().filter_map(|v| v.as_u64()) {
            stack.push((c as usize, world, depth + 1));
        }
    }
    out.reverse();
    Ok(out)
}
