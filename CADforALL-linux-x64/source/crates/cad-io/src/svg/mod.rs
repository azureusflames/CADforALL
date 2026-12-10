//! SVG export of 2D curves (used by drawings).
//!
//! Model coordinates are millimetres with Y up; the SVG uses a mm-sized
//! viewport with Y flipped. Arcs/circles/ellipses are written as native SVG
//! elements, splines as polylines.

mod path;
#[cfg(test)]
mod tests;

use crate::common::xml::escape;
use cad_core::DVec2;
use cad_geom::Curve2;
use std::fmt::Write;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Dash {
    #[default]
    Solid,
    Hidden,
    Center,
    Phantom,
    Dashed,
    /// Custom dash array in mm.
    Custom(Vec<f64>),
}

impl Dash {
    fn array(&self) -> Option<String> {
        let v: &[f64] = match self {
            Dash::Solid => return None,
            Dash::Hidden => &[3.0, 1.5],
            Dash::Center => &[12.0, 3.0, 3.0, 3.0],
            Dash::Phantom => &[12.0, 3.0, 3.0, 3.0, 3.0, 3.0],
            Dash::Dashed => &[6.0, 3.0],
            Dash::Custom(v) => v,
        };
        Some(v.iter().map(|x| format!("{}", x)).collect::<Vec<_>>().join(" "))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SvgStyle {
    pub stroke: [u8; 3],
    /// Stroke width in mm.
    pub width: f64,
    pub dash: Dash,
    /// Optional fill (RGBA) for closed curves.
    pub fill: Option<[u8; 4]>,
}

impl Default for SvgStyle {
    fn default() -> Self {
        SvgStyle { stroke: [0, 0, 0], width: 0.35, dash: Dash::Solid, fill: None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SvgItem {
    Curve { curve: Curve2, style: SvgStyle },
    Polyline { points: Vec<DVec2>, closed: bool, style: SvgStyle },
    /// `height` in mm, `rotation` in radians (CCW).
    Text { pos: DVec2, text: String, height: f64, rotation: f64, color: [u8; 3] },
}

#[derive(Clone, Debug, PartialEq)]
pub struct SvgOptions {
    /// Drawing area (min, max) in model mm; computed from the items when None.
    pub bounds: Option<(DVec2, DVec2)>,
    pub margin: f64,
    pub background: Option<[u8; 3]>,
}

impl Default for SvgOptions {
    fn default() -> Self {
        SvgOptions { bounds: None, margin: 5.0, background: None }
    }
}

fn rgb(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn style_attr(s: &SvgStyle) -> String {
    let mut a = format!("stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"", rgb(s.stroke), s.width);
    match s.fill {
        Some(f) => {
            let _ = write!(a, " fill=\"{}\" fill-opacity=\"{}\"", rgb([f[0], f[1], f[2]]), f[3] as f64 / 255.0);
        }
        None => a.push_str(" fill=\"none\""),
    }
    if let Some(d) = s.dash.array() {
        let _ = write!(a, " stroke-dasharray=\"{d}\"");
    }
    a
}

fn bounds(items: &[SvgItem]) -> (DVec2, DVec2) {
    let mut lo = DVec2::splat(f64::INFINITY);
    let mut hi = DVec2::splat(f64::NEG_INFINITY);
    let mut add = |p: DVec2| {
        if p.is_finite() {
            lo = lo.min(p);
            hi = hi.max(p);
        }
    };
    for it in items {
        match it {
            SvgItem::Curve { curve, .. } => curve.tessellate(0.05).into_iter().for_each(&mut add),
            SvgItem::Polyline { points, .. } => points.iter().copied().for_each(&mut add),
            SvgItem::Text { pos, height, .. } => {
                add(*pos);
                add(*pos + DVec2::new(0.0, *height));
            }
        }
    }
    if lo.x > hi.x { (DVec2::ZERO, DVec2::splat(1.0)) } else { (lo, hi) }
}

/// Render items into an SVG document.
pub fn write(items: &[SvgItem], opts: &SvgOptions) -> String {
    let (lo, hi) = opts.bounds.unwrap_or_else(|| bounds(items));
    let m = opts.margin.max(0.0);
    let (w, h) = ((hi.x - lo.x) + 2.0 * m, (hi.y - lo.y) + 2.0 * m);
    let map = path::Mapper { x0: lo.x - m, y_top: hi.y + m };
    let mut s = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" version=\"1.1\" \
         width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">\n"
    );
    if let Some(bg) = opts.background {
        let _ = writeln!(s, "<rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"{}\"/>", rgb(bg));
    }
    for it in items {
        match it {
            SvgItem::Curve { curve, style } => {
                let _ = writeln!(s, "{}", path::curve_element(&map, curve, &style_attr(style)));
            }
            SvgItem::Polyline { points, closed, style } if points.len() >= 2 => {
                let tag = if *closed { "polygon" } else { "polyline" };
                let pts: Vec<String> = points.iter().map(|p| { let q = map.p(*p); format!("{},{}", q.x, q.y) }).collect();
                let _ = writeln!(s, "<{tag} points=\"{}\" {}/>", pts.join(" "), style_attr(style));
            }
            SvgItem::Polyline { .. } => {}
            SvgItem::Text { pos, text, height, rotation, color } => {
                let q = map.p(*pos);
                let _ = writeln!(
                    s,
                    "<text x=\"{}\" y=\"{}\" font-family=\"sans-serif\" font-size=\"{}\" fill=\"{}\" transform=\"rotate({} {} {})\">{}</text>",
                    q.x, q.y, height, rgb(*color), -rotation.to_degrees(), q.x, q.y, escape(text)
                );
            }
        }
    }
    s.push_str("</svg>\n");
    s
}

pub fn write_file(path: &std::path::Path, items: &[SvgItem], opts: &SvgOptions) -> crate::Result<()> {
    std::fs::write(path, write(items, opts))?;
    Ok(())
}
