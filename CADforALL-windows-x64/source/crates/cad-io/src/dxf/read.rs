//! DXF reader: sections, tables, entities.

use super::codes::{pairs, records, Rec};
use super::entities::{common, geometry, polyline};
use super::{DxfDocument, DxfEntity, DxfGeometry, DxfLayer, LineType};
use crate::Result;
use cad_core::LengthUnit;

fn insunits(code: i64) -> Option<LengthUnit> {
    Some(match code {
        1 => LengthUnit::Inch,
        2 => LengthUnit::Foot,
        4 => LengthUnit::Millimeter,
        5 => LengthUnit::Centimeter,
        6 => LengthUnit::Meter,
        _ => return None,
    })
}

fn push(doc: &mut DxfDocument, r: &Rec, geoms: Vec<DxfGeometry>) {
    let (layer, color, linetype) = common(r);
    for g in geoms {
        doc.entities.push(DxfEntity { geometry: g, layer: layer.clone(), color, linetype: linetype.clone() });
    }
}

/// Parse DXF text.
pub fn read(text: &str) -> Result<DxfDocument> {
    let recs = records(pairs(text)?);
    let mut doc = DxfDocument::default();
    let mut section = String::new();
    let mut in_block = false;
    let mut i = 0;
    while i < recs.len() {
        let r = &recs[i];
        i += 1;
        match r.kind.as_str() {
            "SECTION" => {
                section = r.str(2).unwrap_or("").trim().to_ascii_uppercase();
                if section == "HEADER"
                    && let Some(p) = r.pairs.iter().position(|p| p.0 == 9 && p.1.trim() == "$INSUNITS") {
                        doc.units = r.pairs.get(p + 1).and_then(|v| v.1.trim().parse().ok()).and_then(insunits);
                    }
                continue;
            }
            "ENDSEC" => {
                section.clear();
                continue;
            }
            "BLOCK" => in_block = true,
            "ENDBLK" => in_block = false,
            _ => {}
        }
        if section == "TABLES" && r.kind == "LAYER" {
            let name = r.str(2).unwrap_or("0").trim().to_string();
            let color = r.i(62).map(|c| c.unsigned_abs().clamp(1, 255) as u8).unwrap_or(7);
            let lt = LineType::from_dxf(r.str(6).unwrap_or("CONTINUOUS").trim());
            doc.layers.push(DxfLayer { name, color, linetype: if lt == LineType::ByLayer { LineType::Continuous } else { lt } });
            continue;
        }
        let in_entities = section == "ENTITIES" || (section.is_empty() && !in_block);
        if !in_entities || in_block {
            continue;
        }
        if r.kind == "POLYLINE" {
            let start = i;
            while i < recs.len() && recs[i].kind == "VERTEX" {
                i += 1;
            }
            let verts = &recs[start..i];
            if i < recs.len() && recs[i].kind == "SEQEND" {
                i += 1;
            }
            let g = polyline(r, verts).into_iter().map(DxfGeometry::Curve).collect();
            push(&mut doc, r, g);
            continue;
        }
        push(&mut doc, r, geometry(r));
    }
    Ok(doc)
}
