//! glTF / GLB writer.

use super::normals::build_render_mesh;
use crate::common::base64;
use crate::{IoError, MeshBody, Result};
use cad_core::DMat4;
use serde_json::{json, Value};

fn pad4(buf: &mut Vec<u8>, byte: u8) {
    while !buf.len().is_multiple_of(4) {
        buf.push(byte);
    }
}

/// Build (json document, binary buffer).
fn build(bodies: &[MeshBody]) -> Result<(Value, Vec<u8>)> {
    let mut bin: Vec<u8> = Vec::new();
    let (mut views, mut accessors, mut meshes, mut nodes, mut materials) = (vec![], vec![], vec![], vec![], vec![]);
    let mut children = vec![];
    for b in bodies {
        let rm = build_render_mesh(&b.mesh);
        if rm.indices.is_empty() {
            continue;
        }
        let mut add_view = |bytes: &[u8], target: u32, bin: &mut Vec<u8>| -> usize {
            pad4(bin, 0);
            let off = bin.len();
            bin.extend_from_slice(bytes);
            views.push(json!({"buffer": 0, "byteOffset": off, "byteLength": bytes.len(), "target": target}));
            views.len() - 1
        };
        let flat = |v: &[[f32; 3]]| v.iter().flat_map(|p| p.iter().flat_map(|x| x.to_le_bytes())).collect::<Vec<u8>>();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &rm.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let pv = add_view(&flat(&rm.positions), 34962, &mut bin);
        let nv = add_view(&flat(&rm.normals), 34962, &mut bin);
        let idx: Vec<u8> = rm.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let iv = add_view(&idx, 34963, &mut bin);
        let n = rm.positions.len();
        accessors.push(json!({"bufferView": pv, "componentType": 5126, "count": n, "type": "VEC3", "min": lo, "max": hi}));
        accessors.push(json!({"bufferView": nv, "componentType": 5126, "count": n, "type": "VEC3"}));
        accessors.push(json!({"bufferView": iv, "componentType": 5125, "count": rm.indices.len(), "type": "SCALAR"}));
        let a0 = accessors.len() - 3;
        let c = b.color.unwrap_or([0.8, 0.8, 0.8, 1.0]);
        let mut mat = json!({"name": format!("{}_material", b.name),
            "pbrMetallicRoughness": {"baseColorFactor": c, "metallicFactor": 0.0, "roughnessFactor": 0.6}});
        if c[3] < 1.0 {
            mat["alphaMode"] = json!("BLEND");
        }
        materials.push(mat);
        meshes.push(json!({"name": b.name, "primitives": [{"attributes": {"POSITION": a0, "NORMAL": a0 + 1},
            "indices": a0 + 2, "material": materials.len() - 1, "mode": 4}]}));
        let mut node = json!({"name": b.name, "mesh": meshes.len() - 1});
        if b.transform != DMat4::IDENTITY {
            node["matrix"] = json!(b.transform.to_cols_array());
        }
        nodes.push(node);
        children.push(nodes.len() - 1);
    }
    if meshes.is_empty() {
        return Err(IoError::Empty);
    }
    let root = super::gltf_to_cad().inverse();
    nodes.push(json!({"name": "CADforALL (Z-up mm)", "matrix": root.to_cols_array(), "children": children}));
    let doc = json!({
        "asset": {"version": "2.0", "generator": "CADforALL"},
        "scene": 0,
        "scenes": [{"nodes": [nodes.len() - 1]}],
        "nodes": nodes, "meshes": meshes, "materials": materials,
        "accessors": accessors, "bufferViews": views,
        "buffers": [{"byteLength": bin.len()}],
    });
    Ok((doc, bin))
}

/// Binary glTF.
pub fn write_glb(bodies: &[MeshBody]) -> Result<Vec<u8>> {
    let (doc, mut bin) = build(bodies)?;
    let mut js = serde_json::to_vec(&doc)?;
    pad4(&mut js, b' ');
    pad4(&mut bin, 0);
    let total = 12 + 8 + js.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&js);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    Ok(out)
}

/// JSON glTF with the buffer embedded as a base64 data URI.
pub fn write_gltf(bodies: &[MeshBody]) -> Result<String> {
    let (mut doc, bin) = build(bodies)?;
    doc["buffers"][0]["uri"] = json!(format!("data:application/octet-stream;base64,{}", base64::encode(&bin)));
    Ok(serde_json::to_string_pretty(&doc)?)
}
