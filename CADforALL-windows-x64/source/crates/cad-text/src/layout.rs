//! Line layout: glyph placement, kerning, spacing, alignment, rotation.

use crate::font::resolve_font;
use crate::outline::{glyph_contours, Affine2};
use crate::{HAlign, TextError, TextStyle, VAlign};
use cad_core::DVec2;
use cad_geom::Curve2;
use ttf_parser::{Face, GlyphId};

/// Slant of synthetic italics (x += SHEAR * y), ≈ 12°.
const SHEAR: f64 = 0.21;

/// The closed contours of one visible character (outer loops and holes, in
/// whatever orientation the font uses — region detection does not care).
#[derive(Clone, Debug, PartialEq)]
pub struct TextGlyph {
    pub ch: char,
    pub contours: Vec<Vec<Curve2>>,
}

/// Laid-out text in output (sketch) coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLayout {
    /// Visible glyphs only (spaces are skipped).
    pub glyphs: Vec<TextGlyph>,
    /// Text box corners (lower-left, lower-right, upper-right, upper-left) from the
    /// lowest descender to the cap line, rotated with the text.
    pub frame: [DVec2; 4],
    /// Width of the widest line (mm).
    pub width: f64,
}

impl TextLayout {
    pub fn curves(&self) -> impl Iterator<Item = &Curve2> {
        self.glyphs.iter().flat_map(|g| g.contours.iter().flatten())
    }
    pub fn contour_count(&self) -> usize {
        self.glyphs.iter().map(|g| g.contours.len()).sum()
    }
}

/// Cap height in font units (falls back to the bounding box of "H", then 0.7 em).
fn cap_height(face: &Face) -> f64 {
    if let Some(c) = face.capital_height().filter(|c| *c > 0) {
        return f64::from(c);
    }
    face.glyph_index('H')
        .and_then(|g| face.glyph_bounding_box(g))
        .map(|b| f64::from(b.y_max))
        .filter(|h| *h > 0.0)
        .unwrap_or(0.7 * f64::from(face.units_per_em()))
}

fn kerning(face: &Face, a: GlyphId, b: GlyphId) -> f64 {
    let Some(kern) = face.tables().kern else { return 0.0 };
    kern.subtables
        .into_iter()
        .filter(|s| s.horizontal && !s.variable)
        .find_map(|s| s.glyphs_kerning(a, b))
        .map(f64::from)
        .unwrap_or(0.0)
}

/// Pen x positions (font scale applied, mm) of every char in a line, and the line width.
fn line_positions(face: &Face, line: &str, s: f64, spacing: f64) -> (Vec<(char, GlyphId, f64)>, f64) {
    let mut x = 0.0;
    let mut out = Vec::new();
    let mut prev: Option<GlyphId> = None;
    for ch in line.chars() {
        let g = face.glyph_index(ch).unwrap_or(GlyphId(0));
        if let Some(p) = prev {
            x += kerning(face, p, g) * s + spacing;
        }
        out.push((ch, g, x));
        x += f64::from(face.glyph_hor_advance(g).unwrap_or(0)) * s;
        prev = Some(g);
    }
    (out, x)
}

/// Lay out `text` (lines separated by `\n`) with its anchor at `origin`, rotated by
/// `rotation` (radians, CCW) about the anchor.
pub fn layout_text(text: &str, style: &TextStyle, origin: DVec2, rotation: f64) -> Result<TextLayout, TextError> {
    if !(style.height > 0.0 && style.height.is_finite()) {
        return Err(TextError::BadHeight(style.height));
    }
    let font = resolve_font(&style.font, style.bold, style.italic)?;
    let face = Face::parse(font.data.bytes(), 0).map_err(|e| TextError::BadFont(format!("{}: {e}", style.font)))?;
    let s = style.height / cap_height(&face);
    let upem = f64::from(face.units_per_em());
    let (asc, desc) = (f64::from(face.ascender()), f64::from(face.descender()));
    let mut adv = (asc - desc + f64::from(face.line_gap())) * s;
    if adv <= 0.0 {
        adv = 1.2 * upem * s;
    }
    let shear = if font.synthetic_italic { SHEAR } else { 0.0 };
    let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let n = lines.len() as f64;
    let voff = match style.valign {
        VAlign::Baseline => 0.0,
        VAlign::Top => -style.height,
        VAlign::Middle => -(style.height - (n - 1.0) * adv) * 0.5,
    };
    let place = Affine2::translation(origin).then_after(&Affine2::rotation(rotation));
    let tol = style.height * 1e-5;
    let (mut glyphs, mut width) = (Vec::new(), 0.0f64);
    let (mut xmin, mut xmax) = (f64::INFINITY, f64::NEG_INFINITY);
    for (i, line) in lines.iter().enumerate() {
        let (pos, w) = line_positions(&face, line, s, style.spacing);
        width = width.max(w);
        let hoff = match style.halign {
            HAlign::Left => 0.0,
            HAlign::Center => -0.5 * w,
            HAlign::Right => -w,
        };
        xmin = xmin.min(hoff);
        xmax = xmax.max(hoff + w);
        let base = voff - i as f64 * adv;
        for (ch, g, x) in pos {
            if ch.is_whitespace() {
                continue;
            }
            let xf = place.then_after(&Affine2::translation(DVec2::new(hoff + x, base))).then_after(&Affine2::scale_shear(s, shear));
            let contours = glyph_contours(&face, g, xf, tol);
            if !contours.is_empty() {
                glyphs.push(TextGlyph { ch, contours });
            }
        }
    }
    if !xmin.is_finite() {
        (xmin, xmax) = (0.0, 0.0);
    }
    let (y0, y1) = (voff - (n - 1.0) * adv + desc * s, voff + style.height);
    let frame = [DVec2::new(xmin, y0), DVec2::new(xmax, y0), DVec2::new(xmax, y1), DVec2::new(xmin, y1)].map(|p| place.apply(p));
    Ok(TextLayout { glyphs, frame, width })
}
