//! SVG export (mm units, y flipped so the sheet origin is bottom-left).

use super::num;
use crate::render::{text::CAP_HEIGHT, LineStyle, Primitive, SheetGraphics, TextAlign};
use std::fmt::Write;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn class(s: LineStyle) -> String {
    s.name().to_ascii_lowercase()
}

pub fn to_svg(g: &SheetGraphics) -> String {
    let h = g.height;
    let fy = |y: f64| num(h - y);
    let mut o = String::new();
    let _ = writeln!(o, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(
        o,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{hh}mm" viewBox="0 0 {w} {hh}">"#,
        w = num(g.width),
        hh = num(h)
    );
    o.push_str("<style>\n");
    for s in LineStyle::ALL {
        let dash = if s.dashes().is_empty() {
            String::new()
        } else {
            format!(" stroke-dasharray:{};", s.dashes().iter().map(|d| num(*d)).collect::<Vec<_>>().join(" "))
        };
        let _ = writeln!(o, ".{} {{ fill:none; stroke:#000; stroke-width:{}; stroke-linecap:round;{} }}", class(s), num(s.width()), dash);
    }
    o.push_str(".fill { fill:#000; stroke:none; }\ntext { font-family:Helvetica, Arial, sans-serif; fill:#000; }\n</style>\n");
    let _ = writeln!(o, r##"<rect x="0" y="0" width="{}" height="{}" fill="#fff"/>"##, num(g.width), num(h));
    for item in &g.items {
        match item {
            Primitive::Polyline { points, closed, style } => {
                let pts: Vec<String> = points.iter().map(|p| format!("{},{}", num(p.x), fy(p.y))).collect();
                let tag = if *closed { "polygon" } else { "polyline" };
                let _ = writeln!(o, r#"<{tag} class="{}" points="{}"/>"#, class(*style), pts.join(" "));
            }
            Primitive::Circle { center, radius, style } => {
                let _ = writeln!(o, r#"<circle class="{}" cx="{}" cy="{}" r="{}"/>"#, class(*style), num(center.x), fy(center.y), num(*radius));
            }
            Primitive::Fill { points, .. } => {
                let pts: Vec<String> = points.iter().map(|p| format!("{},{}", num(p.x), fy(p.y))).collect();
                let _ = writeln!(o, r#"<polygon class="fill" points="{}"/>"#, pts.join(" "));
            }
            Primitive::Text { pos, text, height, angle, align } => {
                let anchor = match align {
                    TextAlign::Left => "start",
                    TextAlign::Center => "middle",
                    TextAlign::Right => "end",
                };
                let (x, y) = (num(pos.x), fy(pos.y));
                let rot = if angle.abs() > 1e-9 { format!(r#" transform="rotate({} {x} {y})""#, num(-angle.to_degrees())) } else { String::new() };
                let _ = writeln!(
                    o,
                    r#"<text x="{x}" y="{y}" font-size="{}" text-anchor="{anchor}"{rot}>{}</text>"#,
                    num(height / CAP_HEIGHT),
                    escape(text)
                );
            }
        }
    }
    o.push_str("</svg>\n");
    o
}
