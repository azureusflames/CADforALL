//! Paint cad-drawing sheet primitives with the egui painter. Line widths and
//! dash patterns scale with the zoom (with a minimum on-screen width).

use super::xform::CanvasXform;
use cad_core::DVec2;
use cad_drawing::render::text::CAP_HEIGHT;
use cad_drawing::render::{LineStyle, Primitive, SheetGraphics, TextAlign};
use egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2};

/// Colours used on the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetColors {
    pub paper: Color32,
    pub ink: Color32,
    pub dim: Color32,
    pub hidden: Color32,
    pub hatch: Color32,
    pub selection: Color32,
    pub hover: Color32,
    pub preview: Color32,
}

impl SheetColors {
    pub fn from_theme(t: &crate::theme::Theme) -> Self {
        SheetColors {
            paper: t.ui.extreme_bg,
            ink: t.ui.text,
            dim: t.sketch.dimension,
            hidden: t.ui.text_weak,
            hatch: t.ui.text_weak,
            selection: t.viewport.selection,
            hover: t.viewport.preselection,
            preview: t.ui.accent,
        }
    }
    pub fn for_style(&self, s: LineStyle) -> Color32 {
        match s {
            LineStyle::Visible | LineStyle::Border | LineStyle::CuttingPlane => self.ink,
            LineStyle::Hidden => self.hidden,
            LineStyle::Hatch => self.hatch,
            LineStyle::Center | LineStyle::Dimension => self.dim,
        }
    }
}

fn stroke_for(x: &CanvasXform, style: LineStyle, color: Color32) -> Stroke {
    Stroke::new(x.len(style.width()).clamp(1.0, 6.0), color)
}

fn path(x: &CanvasXform, pts: &[DVec2], closed: bool) -> Vec<Pos2> {
    let mut v: Vec<Pos2> = pts.iter().map(|p| x.to_screen(*p)).collect();
    if closed && v.len() > 2 {
        v.push(v[0]);
    }
    v
}

fn line_shapes(x: &CanvasXform, pts: Vec<Pos2>, style: LineStyle, color: Color32, out: &mut Vec<Shape>) {
    let stroke = stroke_for(x, style, color);
    let dashes = style.dashes();
    if dashes.is_empty() {
        out.push(Shape::line(pts, stroke));
        return;
    }
    let scale = |v: f64| x.len(v).max(1.5);
    let dash: Vec<f32> = dashes.iter().step_by(2).map(|d| scale(*d)).collect();
    let gap: Vec<f32> = dashes.iter().skip(1).step_by(2).map(|d| scale(*d)).collect();
    Shape::dashed_line_many_with_offset(&pts, stroke, &dash, &gap, 0.0, out);
}

#[allow(clippy::too_many_arguments)]
fn text_shape(painter: &Painter, x: &CanvasXform, pos: DVec2, text: &str, height: f64, angle: f64, align: TextAlign, color: Color32) -> Option<Shape> {
    let size = x.len(height / CAP_HEIGHT);
    if size < 3.0 || text.is_empty() {
        return None;
    }
    let galley = painter.layout_no_wrap(text.to_string(), egui::FontId::proportional(size), color);
    let w = galley.size().x;
    let off = match align {
        TextAlign::Left => 0.0,
        TextAlign::Center => w * 0.5,
        TextAlign::Right => w,
    };
    let (s, c) = (angle.sin() as f32, angle.cos() as f32);
    let dir = Vec2::new(c, -s);
    let up = Vec2::new(-s, -c);
    let ascent = galley.rows.first().map(|r| r.height() * 0.78).unwrap_or(size * 0.9);
    let top_left = x.to_screen(pos) - dir * off + up * ascent;
    Some(egui::epaint::TextShape::new(top_left, galley, color).with_angle(-angle as f32).into())
}

/// Shapes for one primitive in a fixed colour (`None` = style colours).
pub fn primitive_shapes(painter: &Painter, x: &CanvasXform, prim: &Primitive, colors: &SheetColors, over: Option<Color32>, out: &mut Vec<Shape>) {
    let col = |s: LineStyle| over.unwrap_or_else(|| colors.for_style(s));
    match prim {
        Primitive::Polyline { points, closed, style } => line_shapes(x, path(x, points, *closed), *style, col(*style), out),
        Primitive::Circle { center, radius, style } => {
            let n = ((x.len(*radius) / 2.0) as usize).clamp(24, 256);
            let pts: Vec<DVec2> = (0..=n).map(|k| *center + DVec2::from_angle(k as f64 / n as f64 * std::f64::consts::TAU) * *radius).collect();
            line_shapes(x, path(x, &pts, false), *style, col(*style), out);
        }
        Primitive::Fill { points, style } => {
            out.push(Shape::convex_polygon(path(x, points, false), col(*style), Stroke::NONE));
        }
        Primitive::Text { pos, text, height, angle, align } => {
            if let Some(s) = text_shape(painter, x, *pos, text, *height, *angle, *align, over.unwrap_or(colors.ink)) {
                out.push(s);
            }
        }
    }
}

/// Paint all primitives of a sheet.
pub fn paint_graphics(painter: &Painter, x: &CanvasXform, g: &SheetGraphics, colors: &SheetColors, over: Option<Color32>) {
    let mut shapes = Vec::with_capacity(g.items.len());
    for p in &g.items {
        primitive_shapes(painter, x, p, colors, over, &mut shapes);
    }
    painter.extend(shapes);
}

/// The paper with a soft drop shadow.
pub fn paint_paper(painter: &Painter, x: &CanvasXform, w: f64, h: f64, colors: &SheetColors) {
    let r = egui::Rect::from_two_pos(x.to_screen(DVec2::ZERO), x.to_screen(DVec2::new(w, h)));
    painter.rect_filled(r.translate(Vec2::splat(4.0)), 0.0, Color32::from_black_alpha(60));
    painter.rect_filled(r, 0.0, colors.paper);
}
