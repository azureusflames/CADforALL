//! Sheet-space graphics primitives and drawing rendering.

mod sheet_frame;
pub mod text;

pub use sheet_frame::render_sheet_frame;

use crate::annotation::render_annotation;
use crate::drawing::Drawing;
use crate::geometry::ViewGeometry;
use crate::view::{ViewId, ViewKind};
use cad_core::DVec2;
use std::collections::HashMap;

/// Line types; each exporter maps them to stroke styles / layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineStyle {
    Visible,
    Hidden,
    Center,
    Dimension,
    Hatch,
    Border,
    CuttingPlane,
}

impl LineStyle {
    pub const ALL: [LineStyle; 7] =
        [Self::Visible, Self::Hidden, Self::Center, Self::Dimension, Self::Hatch, Self::Border, Self::CuttingPlane];
    /// Stroke width in mm.
    pub fn width(self) -> f64 {
        match self {
            Self::Visible | Self::Border | Self::CuttingPlane => 0.5,
            Self::Hidden => 0.35,
            Self::Center | Self::Dimension => 0.25,
            Self::Hatch => 0.18,
        }
    }
    /// Dash pattern in mm (empty = solid).
    pub fn dashes(self) -> &'static [f64] {
        match self {
            Self::Hidden => &[3.0, 1.5],
            Self::Center => &[8.0, 1.5, 1.5, 1.5],
            Self::CuttingPlane => &[10.0, 2.0, 2.0, 2.0],
            _ => &[],
        }
    }
    /// Layer / class name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Visible => "VISIBLE",
            Self::Hidden => "HIDDEN",
            Self::Center => "CENTER",
            Self::Dimension => "DIMENSION",
            Self::Hatch => "HATCH",
            Self::Border => "BORDER",
            Self::CuttingPlane => "CUTTING",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Primitive {
    Polyline { points: Vec<DVec2>, closed: bool, style: LineStyle },
    Circle { center: DVec2, radius: f64, style: LineStyle },
    /// Filled polygon (arrow heads).
    Fill { points: Vec<DVec2>, style: LineStyle },
    /// `pos` is the baseline anchor; `height` is the cap height in mm; `angle` in radians.
    Text { pos: DVec2, text: String, height: f64, angle: f64, align: TextAlign },
}

/// Everything on one sheet, in sheet mm (origin bottom-left, y up).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetGraphics {
    pub width: f64,
    pub height: f64,
    pub items: Vec<Primitive>,
}

impl SheetGraphics {
    pub fn line(&mut self, a: DVec2, b: DVec2, style: LineStyle) {
        self.items.push(Primitive::Polyline { points: vec![a, b], closed: false, style });
    }
    pub fn text(&mut self, pos: DVec2, text: impl Into<String>, height: f64, angle: f64, align: TextAlign) {
        self.items.push(Primitive::Text { pos, text: text.into(), height, angle, align });
    }
    /// Filled arrow head with its tip at `tip`, pointing along `dir`.
    pub fn arrow(&mut self, tip: DVec2, dir: DVec2, length: f64, width: f64) {
        let d = dir.normalize_or_zero();
        let n = DVec2::new(-d.y, d.x) * (width * 0.5);
        let base = tip - d * length;
        self.items.push(Primitive::Fill { points: vec![tip, base + n, base - n], style: LineStyle::Dimension });
    }
}

/// Render the full sheet: frame, title block, views, section/detail markers, annotations.
pub fn render_drawing(d: &Drawing, geoms: &HashMap<ViewId, ViewGeometry>) -> SheetGraphics {
    let (w, h) = d.sheet.dimensions();
    let mut g = SheetGraphics { width: w, height: h, items: Vec::new() };
    render_sheet_frame(d, &mut g);
    for v in &d.views {
        let Some(geo) = geoms.get(&v.id) else { continue };
        render_view(v, geo, &mut g);
        render_view_markers(d, v, &mut g);
    }
    for a in &d.annotations {
        let view = a.view.and_then(|id| d.view(id).ok());
        render_annotation(a, view, &d.dim_style, &mut g);
    }
    g
}

fn render_view(v: &crate::view::View, geo: &ViewGeometry, g: &mut SheetGraphics) {
    let map = |pts: &[DVec2]| pts.iter().map(|p| v.to_sheet(*p)).collect::<Vec<_>>();
    for r in &geo.section_hatch_regions {
        for [a, b] in r.hatch_lines(r.pattern.spacing / v.scale) {
            g.line(v.to_sheet(a), v.to_sheet(b), LineStyle::Hatch);
        }
    }
    for (lines, style) in [(&geo.hidden, LineStyle::Hidden), (&geo.visible, LineStyle::Visible), (&geo.silhouettes, LineStyle::Visible), (&geo.thin, LineStyle::Dimension)] {
        for l in lines {
            g.items.push(Primitive::Polyline { points: map(&l.points), closed: false, style });
        }
    }
    if let Some((c, r)) = geo.crop_circle {
        g.items.push(Primitive::Circle { center: v.to_sheet(c), radius: r * v.scale, style: LineStyle::Dimension });
    }
    if v.show_label {
        let bottom = geo.bounds().map(|(lo, _)| v.to_sheet(lo).y).unwrap_or(v.position.y);
        let mut label = match &v.kind {
            ViewKind::Section { .. } if !v.label.is_empty() => format!("SECTION {0}-{0}", v.label),
            ViewKind::Detail { .. } if !v.label.is_empty() => format!("DETAIL {}", v.label),
            _ => v.label.clone(),
        };
        if matches!(v.kind, ViewKind::Detail { .. } | ViewKind::Section { .. }) || !label.is_empty() {
            label = format!("{label} ({})", crate::title_block::format_scale(v.scale)).trim().to_string();
        }
        if !label.is_empty() {
            g.text(DVec2::new(v.position.x, bottom - 8.0), label, 3.5, 0.0, TextAlign::Center);
        }
    }
}

/// Cutting lines and detail circles drawn on the parent of section/detail views.
fn render_view_markers(d: &Drawing, v: &crate::view::View, g: &mut SheetGraphics) {
    match &v.kind {
        ViewKind::Section { parent, line, .. } => {
            let (Ok(p), Ok(pf), Ok(vf)) = (d.view(*parent), d.view_frame(*parent), d.view_frame(v.id)) else { return };
            let (a, b) = (p.to_sheet(line[0]), p.to_sheet(line[1]));
            let dir = (b - a).normalize_or_zero();
            let (a, b) = (a - dir * 3.0, b + dir * 3.0);
            g.line(a, b, LineStyle::CuttingPlane);
            // Arrows point along the viewing direction (-normal) as seen in the parent.
            let look = -DVec2::new(vf.dir.dot(pf.right), vf.dir.dot(pf.up)).normalize_or_zero();
            for end in [a, b] {
                g.line(end, end + look * 8.0, LineStyle::Dimension);
                g.arrow(end + look * 8.0, look, 3.0, 1.2);
                g.text(end + look * 11.0 - DVec2::new(0.0, 1.75), v.label.clone(), 3.5, 0.0, TextAlign::Center);
            }
        }
        ViewKind::Detail { parent, center, radius } => {
            let Ok(p) = d.view(*parent) else { return };
            let c = p.to_sheet(*center);
            let r = radius * p.scale;
            g.items.push(Primitive::Circle { center: c, radius: r, style: LineStyle::Dimension });
            g.text(c + DVec2::new(r * 0.75 + 1.5, r * 0.75 + 1.5), v.label.clone(), 3.5, 0.0, TextAlign::Left);
        }
        _ => {}
    }
}
