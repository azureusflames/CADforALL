//! Annotation → sheet primitives.

use super::{Annotation, AnnotationKind, DimStyle, LinearOrientation, OrdinateAxis};
use crate::render::text::text_width;
use crate::render::{LineStyle, Primitive, SheetGraphics, TextAlign};
use crate::view::View;
use cad_core::DVec2;

/// Keep text upright: angles in (-90°, 90°].
fn readable(angle: f64) -> f64 {
    let a = cad_core::normalize_angle(angle);
    let a = if a > std::f64::consts::PI { a - std::f64::consts::TAU } else { a };
    if a > std::f64::consts::FRAC_PI_2 + 1e-9 {
        a - std::f64::consts::PI
    } else if a <= -std::f64::consts::FRAC_PI_2 + 1e-9 {
        a + std::f64::consts::PI
    } else {
        a
    }
}

pub fn render_annotation(a: &Annotation, view: Option<&View>, s: &DimStyle, g: &mut SheetGraphics) {
    let map = |p: DVec2| view.map(|v| v.to_sheet(p)).unwrap_or(p);
    let text = a.text(s).unwrap_or_default();
    let th = s.text_height;
    match &a.kind {
        AnnotationKind::Linear { p1, p2, orientation, offset, .. } => {
            let (q1, q2) = (map(p1.local), map(p2.local));
            let (dir, nrm) = match orientation {
                LinearOrientation::Horizontal => (DVec2::X, DVec2::Y),
                LinearOrientation::Vertical => (DVec2::Y, DVec2::X),
                LinearOrientation::Aligned => {
                    let d = (q2 - q1).normalize_or_zero();
                    (d, DVec2::new(-d.y, d.x))
                }
            };
            let base = if *offset >= 0.0 { q1.dot(nrm).max(q2.dot(nrm)) } else { q1.dot(nrm).min(q2.dot(nrm)) };
            let line_n = if matches!(orientation, LinearOrientation::Aligned) { q1.dot(nrm) + offset } else { base + offset };
            let foot = |q: DVec2| q + nrm * (line_n - q.dot(nrm));
            let (d1, d2) = (foot(q1), foot(q2));
            for (q, d) in [(q1, d1), (q2, d2)] {
                let v = (d - q).normalize_or_zero();
                if (d - q).length() > s.extension_gap {
                    g.line(q + v * s.extension_gap, d + v * s.extension_overshoot, LineStyle::Dimension);
                }
            }
            g.line(d1, d2, LineStyle::Dimension);
            let along = (d2 - d1).normalize_or_zero();
            g.arrow(d1, -along, s.arrow_length, s.arrow_width);
            g.arrow(d2, along, s.arrow_length, s.arrow_width);
            let ang = readable(dir.y.atan2(dir.x));
            let up = DVec2::new(-ang.sin(), ang.cos());
            g.text((d1 + d2) * 0.5 + up * 1.0, text, th, ang, TextAlign::Center);
        }
        AnnotationKind::Radius { center, on_circle, .. } => {
            let (c, p) = (map(center.local), map(on_circle.local));
            let d = (p - c).normalize_or_zero();
            let tail = p + d * (text_width(&text, th) + 4.0);
            g.line(c, tail, LineStyle::Dimension);
            g.arrow(p, d, s.arrow_length, s.arrow_width);
            g.text(p + d * 2.0 + DVec2::Y, text, th, readable(d.y.atan2(d.x)), if d.x >= 0.0 { TextAlign::Left } else { TextAlign::Right });
        }
        AnnotationKind::Diameter { center, on_circle, .. } => {
            let (c, p) = (map(center.local), map(on_circle.local));
            let d = (p - c).normalize_or_zero();
            let q = c * 2.0 - p;
            g.line(q, p + d * (text_width(&text, th) + 4.0), LineStyle::Dimension);
            g.arrow(p, d, s.arrow_length, s.arrow_width);
            g.arrow(q, -d, s.arrow_length, s.arrow_width);
            g.text(p + d * 2.0 + DVec2::Y, text, th, readable(d.y.atan2(d.x)), if d.x >= 0.0 { TextAlign::Left } else { TextAlign::Right });
        }
        AnnotationKind::Angle { vertex, p1, radius, .. } => {
            let v = map(vertex.local);
            let a0 = (map(p1.local) - v).to_angle();
            let sweep = a.measured_value().unwrap_or(0.0);
            let n = ((sweep / 0.05).ceil() as usize).max(2);
            let pts: Vec<DVec2> = (0..=n).map(|k| v + DVec2::from_angle(a0 + sweep * k as f64 / n as f64) * *radius).collect();
            let (first, last) = (pts[0], pts[n]);
            g.items.push(Primitive::Polyline { points: pts, closed: false, style: LineStyle::Dimension });
            g.line(v, first, LineStyle::Dimension);
            g.line(v, last, LineStyle::Dimension);
            g.arrow(first, -DVec2::from_angle(a0 + std::f64::consts::FRAC_PI_2), s.arrow_length, s.arrow_width);
            g.arrow(last, DVec2::from_angle(a0 + sweep + std::f64::consts::FRAC_PI_2), s.arrow_length, s.arrow_width);
            g.text(v + DVec2::from_angle(a0 + sweep / 2.0) * (radius + 2.0), text, th, 0.0, TextAlign::Center);
        }
        AnnotationKind::Ordinate { point, axis, text_offset, .. } => {
            let p = map(point.local);
            let t = p + *text_offset;
            g.line(p, t, LineStyle::Dimension);
            let ang = if *axis == OrdinateAxis::X { std::f64::consts::FRAC_PI_2 } else { 0.0 };
            g.text(t, text, th, ang, TextAlign::Left);
        }
        AnnotationKind::Note { position, text, height } => {
            let h = if *height > 0.0 { *height } else { th };
            for (i, line) in text.lines().enumerate() {
                g.text(map(position.local) - DVec2::Y * (i as f64 * h * 1.6), line, h, 0.0, TextAlign::Left);
            }
        }
        AnnotationKind::CenterMark { center, size } => {
            let c = map(center.local);
            g.line(c - DVec2::X * *size, c + DVec2::X * *size, LineStyle::Center);
            g.line(c - DVec2::Y * *size, c + DVec2::Y * *size, LineStyle::Center);
        }
        AnnotationKind::Centerline { p1, p2 } => {
            let (a, b) = (map(p1.local), map(p2.local));
            let d = (b - a).normalize_or_zero() * 2.0;
            g.line(a - d, b + d, LineStyle::Center);
        }
        AnnotationKind::Leader { points, text } => {
            let pts: Vec<DVec2> = points.iter().map(|p| map(p.local)).collect();
            if pts.len() >= 2 {
                g.arrow(pts[0], pts[0] - pts[1], s.arrow_length, s.arrow_width);
                let last = pts[pts.len() - 1];
                let right = last.x >= pts[pts.len() - 2].x;
                g.items.push(Primitive::Polyline { points: pts, closed: false, style: LineStyle::Dimension });
                let off = if right { DVec2::new(1.0, -th / 2.0) } else { DVec2::new(-1.0, -th / 2.0) };
                g.text(last + off, text.clone(), th, 0.0, if right { TextAlign::Left } else { TextAlign::Right });
            }
        }
        AnnotationKind::Gdt { position, cells } => {
            let mut x = map(position.local);
            let h = th * 2.0;
            for c in cells {
                let w = text_width(c, th) + 3.0;
                let pts = vec![x, x + DVec2::X * w, x + DVec2::new(w, h), x + DVec2::Y * h];
                g.items.push(Primitive::Polyline { points: pts, closed: true, style: LineStyle::Dimension });
                g.text(x + DVec2::new(w / 2.0, (h - th) / 2.0), c.clone(), th, 0.0, TextAlign::Center);
                x.x += w;
            }
        }
    }
}
