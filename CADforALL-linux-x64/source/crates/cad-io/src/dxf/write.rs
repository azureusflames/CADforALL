//! DXF R12 (AC1009) writer.

use super::color::rgb_to_aci;
use super::{DxfColor, DxfDocument, DxfEntity, DxfGeometry, DxfLayer, LineType};
use cad_core::DVec2;
use cad_geom::Curve2;
use std::fmt::Write;

/// A polyline for drawing export (projected edges, hidden lines, centre lines).
#[derive(Clone, Debug, PartialEq)]
pub struct DrawingPolyline {
    pub points: Vec<DVec2>,
    pub closed: bool,
    pub layer: String,
    pub linetype: LineType,
    pub color: DxfColor,
}

struct W(String);

impl W {
    fn g(&mut self, code: i32, v: impl std::fmt::Display) {
        let _ = write!(self.0, "{code:>3}\n{v}\n");
    }
    fn xy(&mut self, base: i32, p: DVec2) {
        self.g(base, num(p.x));
        self.g(base + 10, num(p.y));
        self.g(base + 20, "0.0");
    }
    fn props(&mut self, kind: &str, layer: &str, color: DxfColor, lt: &LineType) {
        self.g(0, kind);
        self.g(8, if layer.is_empty() { "0" } else { layer });
        if !matches!(lt, LineType::ByLayer) {
            self.g(6, lt.dxf_name());
        }
        match color {
            DxfColor::ByLayer => {}
            DxfColor::Aci(i) => self.g(62, i),
            DxfColor::Rgb(c) => self.g(62, rgb_to_aci(c)),
        }
    }
}

fn num(v: f64) -> String {
    if !v.is_finite() {
        return "0.0".into();
    }
    let s = format!("{}", (v * 1e10).round() / 1e10);
    if s.contains('.') { s } else { s + ".0" }
}

/// Text encoded for R12 (non-ASCII as `\U+XXXX`).
fn encode_text(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii() && c != '\n' { c.to_string() } else if c == '\n' { " ".into() } else { format!("\\U+{:04X}", c as u32) })
        .collect()
}

const LTYPES: [(&str, &str, &[f64]); 5] = [
    ("CONTINUOUS", "Solid line", &[]),
    ("HIDDEN", "Hidden __ __ __", &[3.0, -1.5]),
    ("CENTER", "Center ____ _ ____", &[12.0, -3.0, 3.0, -3.0]),
    ("PHANTOM", "Phantom ____ _ _ ____", &[12.0, -3.0, 3.0, -3.0, 3.0, -3.0]),
    ("DASHED", "Dashed __ __", &[6.0, -3.0]),
];

fn header_and_tables(w: &mut W, layers: &[DxfLayer]) {
    w.g(0, "SECTION");
    w.g(2, "HEADER");
    w.g(9, "$ACADVER");
    w.g(1, "AC1009");
    w.g(9, "$INSBASE");
    w.xy(10, DVec2::ZERO);
    w.g(9, "$LTSCALE");
    w.g(40, "1.0");
    w.g(0, "ENDSEC");
    w.g(0, "SECTION");
    w.g(2, "TABLES");
    w.g(0, "TABLE");
    w.g(2, "LTYPE");
    w.g(70, LTYPES.len());
    for (name, desc, pat) in LTYPES {
        w.g(0, "LTYPE");
        w.g(2, name);
        w.g(70, 0);
        w.g(3, desc);
        w.g(72, 65);
        w.g(73, pat.len());
        w.g(40, num(pat.iter().map(|x| x.abs()).sum()));
        for p in pat {
            w.g(49, num(*p));
        }
    }
    w.g(0, "ENDTAB");
    w.g(0, "TABLE");
    w.g(2, "LAYER");
    w.g(70, layers.len());
    for l in layers {
        w.g(0, "LAYER");
        w.g(2, &l.name);
        w.g(70, 0);
        w.g(62, l.color.max(1));
        w.g(6, if l.linetype == LineType::ByLayer { "CONTINUOUS" } else { l.linetype.dxf_name() });
    }
    w.g(0, "ENDTAB");
    w.g(0, "ENDSEC");
}

fn polyline(w: &mut W, pts: &[DVec2], closed: bool, layer: &str, color: DxfColor, lt: &LineType) {
    if pts.len() < 2 {
        return;
    }
    w.props("POLYLINE", layer, color, lt);
    w.g(66, 1);
    w.xy(10, DVec2::ZERO);
    w.g(70, if closed { 1 } else { 0 });
    for p in pts {
        w.g(0, "VERTEX");
        w.g(8, if layer.is_empty() { "0" } else { layer });
        w.xy(10, *p);
    }
    w.g(0, "SEQEND");
    w.g(8, if layer.is_empty() { "0" } else { layer });
}

fn entity(w: &mut W, e: &DxfEntity) {
    let (l, c, lt) = (e.layer.as_str(), e.color, &e.linetype);
    match &e.geometry {
        DxfGeometry::Point(p) => {
            w.props("POINT", l, c, lt);
            w.xy(10, *p);
        }
        DxfGeometry::Text { pos, height, rotation, text } => {
            w.props("TEXT", l, c, lt);
            w.xy(10, *pos);
            w.g(40, num(*height));
            w.g(1, encode_text(text));
            if rotation.abs() > 1e-12 {
                w.g(50, num(rotation.to_degrees()));
            }
        }
        DxfGeometry::Curve(cv) => match cv {
            Curve2::Line { a, b } => {
                w.props("LINE", l, c, lt);
                w.xy(10, *a);
                w.xy(11, *b);
            }
            Curve2::Circle { center, radius } => {
                w.props("CIRCLE", l, c, lt);
                w.xy(10, *center);
                w.g(40, num(*radius));
            }
            Curve2::Arc { center, radius, start_angle, end_angle, ccw } => {
                let (s, e2) = if *ccw { (*start_angle, *end_angle) } else { (*end_angle, *start_angle) };
                w.props("ARC", l, c, lt);
                w.xy(10, *center);
                w.g(40, num(*radius));
                w.g(50, num(s.to_degrees().rem_euclid(360.0)));
                let mut ed = e2.to_degrees().rem_euclid(360.0);
                if (ed - s.to_degrees().rem_euclid(360.0)).abs() < 1e-9 {
                    ed += 360.0;
                }
                w.g(51, num(ed));
            }
            other => {
                let pts = other.tessellate(0.01);
                let closed = other.is_closed() && pts.len() > 2;
                let pts = if closed { &pts[..pts.len() - 1] } else { &pts[..] };
                polyline(w, pts, closed, l, c, lt);
            }
        },
    }
}

fn layers_for(entities_layers: impl Iterator<Item = String>, given: &[DxfLayer]) -> Vec<DxfLayer> {
    let mut out: Vec<DxfLayer> = given.to_vec();
    if !out.iter().any(|l| l.name == "0") {
        out.insert(0, DxfLayer { name: "0".into(), color: 7, linetype: LineType::Continuous });
    }
    for name in entities_layers {
        if !out.iter().any(|l| l.name == name) {
            out.push(DxfLayer { name, color: 7, linetype: LineType::Continuous });
        }
    }
    out
}

/// Write entities as an R12 DXF (layers created automatically).
pub fn write(entities: &[DxfEntity]) -> String {
    write_document(&DxfDocument { entities: entities.to_vec(), ..Default::default() })
}

/// Write a full document (explicit layer table merged with used layers).
pub fn write_document(doc: &DxfDocument) -> String {
    let layers = layers_for(doc.entities.iter().map(|e| e.layer.clone()), &doc.layers);
    let mut w = W(String::new());
    header_and_tables(&mut w, &layers);
    w.g(0, "SECTION");
    w.g(2, "ENTITIES");
    for e in &doc.entities {
        entity(&mut w, e);
    }
    w.g(0, "ENDSEC");
    w.g(0, "EOF");
    w.0
}

/// Drawing export: polylines with linetypes (CONTINUOUS / HIDDEN / CENTER ...).
pub fn write_polylines(polys: &[DrawingPolyline]) -> String {
    let layers = layers_for(polys.iter().map(|p| p.layer.clone()), &[]);
    let mut w = W(String::new());
    header_and_tables(&mut w, &layers);
    w.g(0, "SECTION");
    w.g(2, "ENTITIES");
    for p in polys {
        if p.points.len() == 2 && !p.closed {
            w.props("LINE", &p.layer, p.color, &p.linetype);
            w.xy(10, p.points[0]);
            w.xy(11, p.points[1]);
        } else {
            polyline(&mut w, &p.points, p.closed, &p.layer, p.color, &p.linetype);
        }
    }
    w.g(0, "ENDSEC");
    w.g(0, "EOF");
    w.0
}
