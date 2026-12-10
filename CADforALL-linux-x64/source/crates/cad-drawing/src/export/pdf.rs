//! Minimal hand-written PDF 1.4: one page, vector paths, Helvetica text.

use crate::render::{text::{text_width, CAP_HEIGHT}, LineStyle, Primitive, SheetGraphics, TextAlign};
use std::fmt::Write;

const PT: f64 = 72.0 / 25.4;

fn n(v: f64) -> String {
    super::num(v * PT)
}

/// PDF string literal in WinAnsiEncoding with escapes (output stays ASCII).
fn pdf_string(s: &str) -> String {
    let mut o = String::from("(");
    for c in s.chars() {
        match c {
            '(' | ')' | '\\' => {
                o.push('\\');
                o.push(c);
            }
            ' '..='~' => o.push(c),
            '\u{a0}'..='\u{ff}' => {
                let _ = write!(o, "\\{:03o}", c as u32);
            }
            _ => o.push('?'),
        }
    }
    o.push(')');
    o
}

fn stroke_setup(o: &mut String, s: LineStyle) {
    let dash: Vec<String> = s.dashes().iter().map(|d| n(*d)).collect();
    let _ = writeln!(o, "{} w [{}] 0 d", n(s.width()), dash.join(" "));
}

fn content(g: &SheetGraphics) -> String {
    let mut o = String::from("1 J 1 j 0 G 0 g\n");
    for item in &g.items {
        match item {
            Primitive::Polyline { points, closed, style } if points.len() >= 2 => {
                stroke_setup(&mut o, *style);
                let _ = write!(o, "{} {} m", n(points[0].x), n(points[0].y));
                for p in &points[1..] {
                    let _ = write!(o, " {} {} l", n(p.x), n(p.y));
                }
                o.push_str(if *closed { " h S\n" } else { " S\n" });
            }
            Primitive::Polyline { .. } => {}
            Primitive::Circle { center, radius, style } => {
                stroke_setup(&mut o, *style);
                // Four cubic Béziers.
                let k = 0.552_284_75 * radius;
                let (cx, cy, r) = (center.x, center.y, *radius);
                let _ = writeln!(
                    o,
                    "{} {} m {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c {} {} {} {} {} {} c S",
                    n(cx + r), n(cy),
                    n(cx + r), n(cy + k), n(cx + k), n(cy + r), n(cx), n(cy + r),
                    n(cx - k), n(cy + r), n(cx - r), n(cy + k), n(cx - r), n(cy),
                    n(cx - r), n(cy - k), n(cx - k), n(cy - r), n(cx), n(cy - r),
                    n(cx + k), n(cy - r), n(cx + r), n(cy - k), n(cx + r), n(cy)
                );
            }
            Primitive::Fill { points, .. } if points.len() >= 3 => {
                let _ = write!(o, "{} {} m", n(points[0].x), n(points[0].y));
                for p in &points[1..] {
                    let _ = write!(o, " {} {} l", n(p.x), n(p.y));
                }
                o.push_str(" h f\n");
            }
            Primitive::Fill { .. } => {}
            Primitive::Text { pos, text, height, angle, align } => {
                let w = text_width(text, *height);
                let shift = match align {
                    TextAlign::Left => 0.0,
                    TextAlign::Center => w / 2.0,
                    TextAlign::Right => w,
                };
                let (s, c) = angle.sin_cos();
                let p = *pos - cad_core::DVec2::new(c, s) * shift;
                let size = height / CAP_HEIGHT * PT;
                let _ = writeln!(
                    o,
                    "BT /F1 {} Tf {} {} {} {} {} {} Tm {} Tj ET",
                    super::num(size),
                    super::num(c), super::num(s), super::num(-s), super::num(c),
                    n(p.x), n(p.y),
                    pdf_string(text)
                );
            }
        }
    }
    o
}

/// Serialize the sheet as a single-page PDF document.
pub fn to_pdf(g: &SheetGraphics) -> Vec<u8> {
    let stream = content(g);
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
            n(g.width),
            n(g.height)
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
        format!("<< /Length {} >>\nstream\n{}endstream", stream.len(), stream),
    ];
    let mut out = String::from("%PDF-1.4\n%\u{e2}\u{e3}\u{cf}\u{d3}\n");
    // The binary-marker comment above is UTF-8 here; offsets are byte offsets.
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{}\nendobj\n", i + 1, body);
    }
    let xref = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for off in offsets {
        let _ = writeln!(out, "{off:010} 00000 n ");
    }
    let _ = write!(out, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", objects.len() + 1, xref);
    out.into_bytes()
}
