//! DXF ↔ sketch conversion: DXF import creates a new sketch on a chosen
//! plane; sketches export as DXF (R12) or SVG.

use super::ModelBackend;
use crate::backend::BackendCtx;
use crate::commands::Notification;
use cad_core::DVec2;
use cad_geom::Curve2;
use cad_io::dxf::{DxfDocument, DxfEntity, DxfGeometry};
use cad_io::svg::{SvgItem, SvgOptions, SvgStyle};
use cad_model::feature::SketchFeature;
use cad_model::{FeatureKind, PlaneRef};
use cad_sketch::Sketch;
use std::path::Path;

/// Add one 2D curve to a sketch (exact for lines/circles/arcs/full ellipses,
/// polylines otherwise). Returns the number of entities added.
pub fn add_curve(sk: &mut Sketch, c: &Curve2, scale: f64) -> usize {
    let s = |p: DVec2| p * scale;
    match c {
        Curve2::Line { a, b } => {
            if (a - b).length() < 1e-12 {
                return 0;
            }
            sk.add_line(s(*a), s(*b));
            1
        }
        Curve2::Circle { center, radius } => {
            sk.add_circle(s(*center), radius * scale);
            1
        }
        Curve2::Arc { center, radius, start_angle, end_angle, ccw } => {
            let at = |a: f64| s(*center + DVec2::new(a.cos(), a.sin()) * *radius);
            sk.add_arc(s(*center), at(*start_angle), at(*end_angle), *ccw);
            1
        }
        Curve2::Ellipse { center, major, ratio, start_angle, end_angle } if (end_angle - start_angle - std::f64::consts::TAU).abs() < 1e-9 => {
            sk.add_ellipse(s(*center), s(*center + *major), major.length() * ratio * scale);
            1
        }
        other => {
            let pts = other.tessellate(0.01);
            pts.windows(2).filter(|w| (w[0] - w[1]).length() > 1e-12).map(|w| sk.add_line(s(w[0]), s(w[1]))).count()
        }
    }
}

/// Convert a DXF document to sketch geometry (millimetres).
pub fn dxf_to_sketch(doc: &DxfDocument) -> Sketch {
    let scale = doc.units.map(|u| u.to_mm()).unwrap_or(1.0);
    let mut sk = Sketch::default();
    for e in &doc.entities {
        match &e.geometry {
            DxfGeometry::Curve(c) => {
                add_curve(&mut sk, c, scale);
            }
            DxfGeometry::Point(p) => {
                sk.add_point(*p * scale);
            }
            DxfGeometry::Text { .. } => {}
        }
    }
    sk
}

/// Curves of a sketch: (curve, construction).
pub fn sketch_curves(sk: &Sketch) -> Vec<(Curve2, bool)> {
    sk.entities.values().filter_map(|e| sk.entity_curve(e.id).map(|c| (c, e.construction))).collect()
}

/// Write a sketch as DXF or SVG (by extension).
pub fn export_sketch(sk: &Sketch, p: &Path) -> Result<(), String> {
    let curves = sketch_curves(sk);
    if curves.is_empty() {
        return Err("the sketch is empty".into());
    }
    let svg = p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if svg {
        let items: Vec<SvgItem> = curves
            .into_iter()
            .map(|(curve, constr)| SvgItem::Curve { curve, style: SvgStyle { stroke: if constr { [120, 120, 120] } else { [0, 0, 0] }, ..Default::default() } })
            .collect();
        cad_io::svg::write_file(p, &items, &SvgOptions::default()).map_err(|e| e.to_string())
    } else {
        let ents: Vec<DxfEntity> = curves.into_iter().map(|(c, constr)| DxfEntity::curve(c).on_layer(if constr { "CONSTRUCTION" } else { "0" })).collect();
        cad_io::dxf::write_file(p, &ents).map_err(|e| e.to_string())
    }
}

impl ModelBackend {
    pub(crate) fn import_dxf(&mut self, p: &Path, plane: PlaneRef, ctx: &mut BackendCtx) {
        let doc = match cad_io::dxf::read_file(p) {
            Ok(d) => d,
            Err(e) => return ctx.notify(Notification::error(format!("DXF import failed: {e}"))),
        };
        let sk = dxf_to_sketch(&doc);
        let n = sk.curve_ids().len();
        if sk.entities.is_empty() {
            return ctx.notify(Notification::warn("The DXF file contains no supported geometry"));
        }
        let name = p.file_stem().map(|s| s.to_string_lossy().into_owned());
        self.session.add_feature(self.studio, FeatureKind::Sketch(SketchFeature { plane, sketch: sk }), name);
        ctx.notify(Notification::success(format!("Imported {n} curves as a sketch")));
        ctx.events.push(crate::backend::BackendEvent::ZoomFit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dxf_roundtrip_through_sketch() {
        let mut sk = Sketch::default();
        cad_sketch::ops::rectangle(&mut sk, DVec2::ZERO, DVec2::new(10.0, 5.0));
        sk.add_circle(DVec2::new(5.0, 2.5), 1.0);
        let dir = std::env::temp_dir().join(format!("cadfa-dxf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("s.dxf");
        export_sketch(&sk, &p).unwrap();
        let doc = cad_io::dxf::read_file(&p).unwrap();
        let back = dxf_to_sketch(&doc);
        assert_eq!(back.curve_ids().len(), 5);
        let regions = cad_sketch::regions(&back);
        assert_eq!(regions.len(), 2, "rectangle with hole + disc");
        export_sketch(&sk, &dir.join("s.svg")).unwrap();
        assert!(std::fs::read_to_string(dir.join("s.svg")).unwrap().contains("<svg"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
