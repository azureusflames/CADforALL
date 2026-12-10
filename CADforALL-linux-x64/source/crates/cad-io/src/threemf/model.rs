//! Parsing of one 3MF model part (XML) into plain data.

use crate::common::xml::{attrs, local_name, parse_hex_color};
use crate::{IoError, Result};
use cad_core::{DMat4, DVec3, DVec4};
use cad_mesh::Mesh;
use quick_xml::events::Event;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Component {
    pub path: Option<String>,
    pub object: u32,
    pub transform: DMat4,
}

#[derive(Debug, Default)]
pub struct Object {
    pub name: String,
    pub mesh: Mesh,
    pub material: Option<(u32, usize)>,
    pub first_tri_material: Option<(u32, usize)>,
    pub components: Vec<Component>,
}

#[derive(Debug, Default)]
pub struct ModelPart {
    pub unit: String,
    pub objects: HashMap<u32, Object>,
    /// basematerials / colorgroup id → colours
    pub palettes: HashMap<u32, Vec<[f32; 4]>>,
    pub build: Vec<Component>,
}

pub fn parse_transform(s: &str) -> DMat4 {
    let v: Vec<f64> = s.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    if v.len() != 12 || v.iter().any(|x| !x.is_finite()) {
        return DMat4::IDENTITY;
    }
    DMat4::from_cols(
        DVec4::new(v[0], v[1], v[2], 0.0),
        DVec4::new(v[3], v[4], v[5], 0.0),
        DVec4::new(v[6], v[7], v[8], 0.0),
        DVec4::new(v[9], v[10], v[11], 1.0),
    )
}

fn num<T: std::str::FromStr>(a: &HashMap<String, String>, k: &str) -> Option<T> {
    a.get(k).and_then(|v| v.trim().parse().ok())
}

fn component(a: &HashMap<String, String>) -> Option<Component> {
    Some(Component {
        path: a.get("p:path").or_else(|| a.get("path")).cloned(),
        object: num(a, "objectid")?,
        transform: a.get("transform").map(|t| parse_transform(t)).unwrap_or(DMat4::IDENTITY),
    })
}

/// Parse a model XML document.
pub fn parse_model(xml: &str) -> Result<ModelPart> {
    let mut r = quick_xml::Reader::from_str(xml);
    r.config_mut().trim_text(true);
    let mut part = ModelPart { unit: "millimeter".into(), ..Default::default() };
    let mut cur: Option<(u32, Object)> = None;
    let mut palette: Option<u32> = None;
    loop {
        let ev = r.read_event().map_err(|e| IoError::Xml(e.to_string()))?;
        let (e, is_empty) = match &ev {
            Event::Start(e) => (e, false),
            Event::Empty(e) => (e, true),
            Event::End(e) => {
                let n: &str = e.name().into_inner();
                let n = n.rsplit(':').next().unwrap_or(n);
                match n {
                    "object" => {
                        if let Some((id, o)) = cur.take() {
                            part.objects.insert(id, o);
                        }
                    }
                    "basematerials" | "colorgroup" => palette = None,
                    _ => {}
                }
                continue;
            }
            Event::Eof => break,
            _ => continue,
        };
        let a = attrs(e);
        match local_name(e).as_str() {
            "model" => {
                if let Some(u) = a.get("unit") {
                    part.unit = u.clone();
                }
            }
            "object" => {
                let id = num(&a, "id").unwrap_or(0);
                let o = Object {
                    name: a.get("name").cloned().unwrap_or_else(|| format!("object{id}")),
                    material: num(&a, "pid").map(|p| (p, num(&a, "pindex").unwrap_or(0))),
                    ..Default::default()
                };
                if is_empty {
                    part.objects.insert(id, o);
                } else {
                    cur = Some((id, o));
                }
            }
            "vertex" => {
                if let Some((_, o)) = cur.as_mut() {
                    let p = DVec3::new(num(&a, "x").unwrap_or(0.0), num(&a, "y").unwrap_or(0.0), num(&a, "z").unwrap_or(0.0));
                    o.mesh.positions.push(p);
                }
            }
            "triangle" => {
                if let Some((_, o)) = cur.as_mut() {
                    let n = o.mesh.positions.len() as u32;
                    let t: Option<[u32; 3]> = (|| Some([num(&a, "v1")?, num(&a, "v2")?, num(&a, "v3")?]))();
                    match t {
                        Some(t) if t.iter().all(|&i| i < n) && t[0] != t[1] && t[1] != t[2] && t[0] != t[2] => {
                            o.mesh.triangles.push(t);
                            o.mesh.face_ids.push(0);
                            if o.first_tri_material.is_none()
                                && let Some(p) = num::<u32>(&a, "pid") {
                                    o.first_tri_material = Some((p, num(&a, "p1").unwrap_or(0)));
                                }
                        }
                        _ => return Err(IoError::parse("3MF", "invalid triangle")),
                    }
                }
            }
            "component" => {
                if let (Some((_, o)), Some(c)) = (cur.as_mut(), component(&a)) {
                    o.components.push(c);
                }
            }
            "item" => {
                if let Some(c) = component(&a) {
                    part.build.push(c);
                }
            }
            "basematerials" | "colorgroup" => {
                let id = num(&a, "id").unwrap_or(0);
                part.palettes.entry(id).or_default();
                palette = if is_empty { None } else { Some(id) };
            }
            "base" | "color" => {
                if let Some(p) = palette {
                    let c = a.get("displaycolor").or_else(|| a.get("color")).and_then(|s| parse_hex_color(s));
                    part.palettes.entry(p).or_default().push(c.unwrap_or([0.8, 0.8, 0.8, 1.0]));
                }
            }
            _ => {}
        }
    }
    Ok(part)
}
