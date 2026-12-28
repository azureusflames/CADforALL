//! DXF R12 (AC1009) ASCII export with one layer per line type.

use super::num;
use crate::render::{text::text_width, LineStyle, Primitive, SheetGraphics, TextAlign};
use std::fmt::Write;

fn pair(o: &mut String, code: i32, value: impl std::fmt::Display) {
    let _ = writeln!(o, "{code:>3}\n{value}");
}

fn ltype(s: LineStyle) -> &'static str {
    match s {
        LineStyle::Hidden => "DASHED",
        LineStyle::Center | LineStyle::CuttingPlane => "CENTER",
        _ => "CONTINUOUS",
    }
}

fn tables(o: &mut String) {
    pair(o, 0, "SECTION");
    pair(o, 2, "TABLES");
    pair(o, 0, "TABLE");
    pair(o, 2, "LTYPE");
    pair(o, 70, 3);
    for (name, desc, dashes) in [
        ("CONTINUOUS", "Solid line", &[][..]),
        ("DASHED", "__ __ __", &[3.0, -1.5][..]),
        ("CENTER", "____ _ ____", &[8.0, -1.5, 1.5, -1.5][..]),
    ] {
        pair(o, 0, "LTYPE");
        pair(o, 2, name);
        pair(o, 70, 0);
        pair(o, 3, desc);
        pair(o, 72, 65);
        pair(o, 73, dashes.len());
        pair(o, 40, num(dashes.iter().map(|d: &f64| d.abs()).sum::<f64>()));
        for d in dashes {
            pair(o, 49, num(*d));
        }
    }
    pair(o, 0, "ENDTAB");
    pair(o, 0, "TABLE");
    pair(o, 2, "LAYER");
    pair(o, 70, LineStyle::ALL.len() + 1);
    let mut layers: Vec<(&str, &str, i32)> = LineStyle::ALL.iter().map(|s| (s.name(), ltype(*s), 7)).collect();
    layers.push(("TEXT", "CONTINUOUS", 7));
    for (name, lt, color) in layers {
        pair(o, 0, "LAYER");
        pair(o, 2, name);
        pair(o, 70, 0);
        pair(o, 62, color);
        pair(o, 6, lt);
    }
    pair(o, 0, "ENDTAB");
    pair(o, 0, "ENDSEC");
}

fn line(o: &mut String, layer: &str, a: cad_core::DVec2, b: cad_core::DVec2) {
    pair(o, 0, "LINE");
    pair(o, 8, layer);
    pair(o, 10, num(a.x));
    pair(o, 20, num(a.y));
    pair(o, 30, 0);
    pair(o, 11, num(b.x));
    pair(o, 21, num(b.y));
    pair(o, 31, 0);
}

/// DXF only carries 7-bit single-line text reliably in R12; map symbols to %% codes and strip control chars.
fn dxf_text(s: &str) -> String {
    s.replace('\u{d8}', "%%c")
        .replace('\u{b0}', "%%d")
        .replace('\u{b1}', "%%p")
        .chars()
        .map(|c| if c == '\r' || c == '\n' || c == '\t' { ' ' } else { c })
        .filter(|c| c.is_ascii() && !c.is_ascii_control())
        .collect()
}

pub fn to_dxf(g: &SheetGraphics) -> String {
    let mut o = String::new();
    pair(&mut o, 0, "SECTION");
    pair(&mut o, 2, "HEADER");
    pair(&mut o, 9, "$ACADVER");
    pair(&mut o, 1, "AC1009");
    pair(&mut o, 9, "$EXTMIN");
    pair(&mut o, 10, 0);
    pair(&mut o, 20, 0);
    pair(&mut o, 9, "$EXTMAX");
    pair(&mut o, 10, num(g.width));
    pair(&mut o, 20, num(g.height));
    pair(&mut o, 0, "ENDSEC");
    tables(&mut o);
    pair(&mut o, 0, "SECTION");
    pair(&mut o, 2, "ENTITIES");
    for item in &g.items {
        match item {
            Primitive::Polyline { points, closed, style } => {
                for w in points.windows(2) {
                    line(&mut o, style.name(), w[0], w[1]);
                }
                if *closed && points.len() > 2 {
                    line(&mut o, style.name(), points[points.len() - 1], points[0]);
                }
            }
            Primitive::Circle { center, radius, style } => {
                pair(&mut o, 0, "CIRCLE");
                pair(&mut o, 8, style.name());
                pair(&mut o, 10, num(center.x));
                pair(&mut o, 20, num(center.y));
                pair(&mut o, 30, 0);
                pair(&mut o, 40, num(*radius));
            }
            Primitive::Fill { points, style } if points.len() >= 3 => {
                pair(&mut o, 0, "SOLID");
                pair(&mut o, 8, style.name());
                let p = [points[0], points[1], points[2], points[2]];
                for (k, q) in p.iter().enumerate() {
                    pair(&mut o, 10 + k as i32, num(q.x));
                    pair(&mut o, 20 + k as i32, num(q.y));
                    pair(&mut o, 30 + k as i32, 0);
                }
            }
            Primitive::Fill { .. } => {}
            Primitive::Text { pos, text, height, angle, align } => {
                let down = cad_core::DVec2::new(angle.sin(), -angle.cos()) * (*height * 1.6);
                let raw_lines: Vec<&str> = if text.is_empty() { vec![""] } else { text.lines().collect() };
                for (li, line_str) in raw_lines.into_iter().enumerate() {
                    let t = dxf_text(line_str);
                    // Shift the insertion point instead of relying on DXF alignment codes.
                    let w = text_width(line_str, *height);
                    let shift = match align {
                        TextAlign::Left => 0.0,
                        TextAlign::Center => w / 2.0,
                        TextAlign::Right => w,
                    };
                    let p = *pos + down * (li as f64) - cad_core::DVec2::from_angle(*angle) * shift;
                    pair(&mut o, 0, "TEXT");
                    pair(&mut o, 8, "TEXT");
                    pair(&mut o, 10, num(p.x));
                    pair(&mut o, 20, num(p.y));
                    pair(&mut o, 30, 0);
                    pair(&mut o, 40, num(*height));
                    pair(&mut o, 1, t);
                    pair(&mut o, 50, num(angle.to_degrees()));
                }
            }
        }
    }
    pair(&mut o, 0, "ENDSEC");
    pair(&mut o, 0, "EOF");
    o
}
