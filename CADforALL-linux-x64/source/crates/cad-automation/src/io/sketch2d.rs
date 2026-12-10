//! Sketch ↔ DXF/SVG conversion (mirrors the GUI's DXF support, without GUI deps).

use cad_core::DVec2;
use cad_geom::Curve2;
use cad_io::dxf::{DxfDocument, DxfEntity, DxfGeometry};
use cad_io::svg::{SvgItem, SvgOptions, SvgStyle};
use cad_sketch::Sketch;
use std::path::Path;

fn add_curve(sk: &mut Sketch, c: &Curve2, scale: f64) {
    let s = |p: DVec2| p * scale;
    match c {
        Curve2::Line { a, b } if (a - b).length() > 1e-12 => {
            sk.add_line(s(*a), s(*b));
        }
        Curve2::Line { .. } => {}
        Curve2::Circle { center, radius } => {
            sk.add_circle(s(*center), radius * scale);
        }
        Curve2::Arc { center, radius, start_angle, end_angle, ccw } => {
            let at = |a: f64| s(*center + DVec2::new(a.cos(), a.sin()) * *radius);
            sk.add_arc(s(*center), at(*start_angle), at(*end_angle), *ccw);
        }
        other => {
            let pts = other.tessellate(0.01);
            for w in pts.windows(2) {
                if (w[0] - w[1]).length() > 1e-12 {
                    sk.add_line(s(w[0]), s(w[1]));
                }
            }
        }
    }
}

/// DXF document → sketch geometry (millimetres).
pub fn dxf_to_sketch(doc: &DxfDocument) -> Sketch {
    let scale = doc.units.map(|u| u.to_mm()).unwrap_or(1.0);
    let mut sk = Sketch::default();
    for e in &doc.entities {
        match &e.geometry {
            DxfGeometry::Curve(c) => add_curve(&mut sk, c, scale),
            DxfGeometry::Point(p) => {
                sk.add_point(*p * scale);
            }
            DxfGeometry::Text { .. } => {}
        }
    }
    sk
}

/// Write a sketch as DXF or SVG (by extension).
pub fn export_sketch(sk: &Sketch, p: &Path) -> Result<(), String> {
    let curves: Vec<(Curve2, bool)> = sk
        .entities
        .values()
        .filter(|e| !e.external)
        .filter_map(|e| sk.entity_curve(e.id).map(|c| (c, e.construction)))
        .collect();
    if curves.is_empty() {
        return Err("the sketch is empty".into());
    }
    let svg = p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if svg {
        let items: Vec<SvgItem> = curves
            .into_iter()
            .map(|(curve, c)| SvgItem::Curve { curve, style: SvgStyle { stroke: if c { [120, 120, 120] } else { [0, 0, 0] }, ..Default::default() } })
            .collect();
        cad_io::svg::write_file(p, &items, &SvgOptions::default()).map_err(|e| e.to_string())
    } else {
        let ents: Vec<DxfEntity> = curves.into_iter().map(|(c, k)| DxfEntity::curve(c).on_layer(if k { "CONSTRUCTION" } else { "0" })).collect();
        cad_io::dxf::write_file(p, &ents).map_err(|e| e.to_string())
    }
}
