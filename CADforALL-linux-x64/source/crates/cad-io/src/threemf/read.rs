//! 3MF reader: package handling and object flattening.

use super::model::{parse_model, ModelPart};
use super::unit_scale;
use crate::{IoError, MeshBody, Result};
use cad_core::DMat4;
use std::collections::HashMap;
use std::io::{Read, Seek};

type Archive<R> = zip::ZipArchive<R>;

fn read_entry<R: Read + Seek>(z: &mut Archive<R>, name: &str) -> Option<String> {
    let name = name.trim_start_matches('/');
    let idx = z.index_for_name(name).or_else(|| {
        // Case-insensitive fallback.
        let lower = name.to_ascii_lowercase();
        (0..z.len()).find(|&i| z.name_for_index(i).and_then(|n| n.ok()).is_some_and(|n| n.to_ascii_lowercase() == lower))
    })?;
    let mut f = z.by_index(idx).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

fn root_model_path<R: Read + Seek>(z: &mut Archive<R>) -> String {
    if let Some(rels) = read_entry(z, "_rels/.rels") {
        let mut r = quick_xml::Reader::from_str(&rels);
        while let Ok(ev) = r.read_event() {
            match ev {
                quick_xml::events::Event::Eof => break,
                quick_xml::events::Event::Empty(e) | quick_xml::events::Event::Start(e) => {
                    let a = crate::common::xml::attrs(&e);
                    if a.get("Type").is_some_and(|t| t.ends_with("/3dmodel"))
                        && let Some(t) = a.get("Target") {
                            return t.trim_start_matches('/').to_string();
                        }
                }
                _ => {}
            }
        }
    }
    "3D/3dmodel.model".into()
}

struct Ctx<R: Read + Seek> {
    zip: Archive<R>,
    parts: HashMap<String, ModelPart>,
    root: String,
    out: Vec<MeshBody>,
}

fn scale_translation(mut m: DMat4, s: f64) -> DMat4 {
    m.w_axis.x *= s;
    m.w_axis.y *= s;
    m.w_axis.z *= s;
    m
}

impl<R: Read + Seek> Ctx<R> {
    fn load(&mut self, path: &str) -> Result<()> {
        if self.parts.contains_key(path) {
            return Ok(());
        }
        let xml = read_entry(&mut self.zip, path).ok_or_else(|| IoError::parse("3MF", format!("missing part {path}")))?;
        let part = parse_model(&xml)?;
        self.parts.insert(path.to_string(), part);
        Ok(())
    }

    fn emit(&mut self, path: &str, id: u32, tf_mm: DMat4, depth: usize) -> Result<()> {
        if depth > 32 {
            return Err(IoError::parse("3MF", "component recursion too deep"));
        }
        self.load(path)?;
        let part = &self.parts[path];
        let s = unit_scale(&part.unit);
        let Some(obj) = part.objects.get(&id) else {
            return Err(IoError::parse("3MF", format!("unknown object id {id}")));
        };
        let comps = obj.components.clone();
        if !obj.mesh.triangles.is_empty() {
            let color = obj.material.or(obj.first_tri_material).and_then(|(p, i)| part.palettes.get(&p)?.get(i).copied());
            let mut mesh = obj.mesh.clone();
            for p in &mut mesh.positions {
                *p *= s;
            }
            self.out.push(MeshBody { name: obj.name.clone(), mesh, transform: tf_mm, color });
        }
        for c in comps {
            let p = c.path.as_deref().map(|p| p.trim_start_matches('/').to_string()).unwrap_or_else(|| path.to_string());
            self.emit(&p, c.object, tf_mm * scale_translation(c.transform, s), depth + 1)?;
        }
        Ok(())
    }
}

/// Read a 3MF package.
pub fn read(data: &[u8]) -> Result<Vec<MeshBody>> {
    let zip = zip::ZipArchive::new(std::io::Cursor::new(data))?;
    let mut ctx = Ctx { zip, parts: HashMap::new(), root: String::new(), out: Vec::new() };
    ctx.root = root_model_path(&mut ctx.zip);
    let root = ctx.root.clone();
    ctx.load(&root)?;
    let root_scale = unit_scale(&ctx.parts[&root].unit);
    let build = ctx.parts[&root].build.clone();
    if build.is_empty() {
        // No build section: emit top-level objects (not referenced as sub-components in root).
        let referenced: std::collections::HashSet<u32> = ctx.parts[&root]
            .objects
            .values()
            .flat_map(|o| o.components.iter().filter(|c| c.path.as_deref().is_none_or(|p| p.trim_start_matches('/') == root)).map(|c| c.object))
            .collect();
        let mut ids: Vec<u32> = ctx.parts[&root].objects.keys().copied().filter(|id| !referenced.contains(id)).collect();
        if ids.is_empty() {
            ids = ctx.parts[&root].objects.keys().copied().collect();
        }
        ids.sort();
        for id in ids {
            ctx.emit(&root, id, DMat4::IDENTITY, 0)?;
        }
    }
    for item in build {
        let p = item.path.as_deref().map(|p| p.trim_start_matches('/').to_string()).unwrap_or_else(|| root.clone());
        ctx.emit(&p, item.object, scale_translation(item.transform, root_scale), 0)?;
    }
    Ok(ctx.out)
}
