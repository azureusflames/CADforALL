//! `ttf_parser::OutlineBuilder` collecting exact, closed contours.

use super::affine::Affine2;
use super::simplify::{bezier, contour_signed_area};
use cad_core::DVec2;
use cad_geom::Curve2;

struct Collector {
    xf: Affine2,
    tol: f64,
    contours: Vec<Vec<Curve2>>,
    cur: Vec<Curve2>,
    start: DVec2,
    pos: DVec2,
}

impl Collector {
    fn map(&self, x: f32, y: f32) -> DVec2 {
        self.xf.apply(DVec2::new(f64::from(x), f64::from(y)))
    }

    /// Append a piece starting at the current position; tiny pieces are dropped
    /// (the next piece then starts at the current position, keeping the loop closed).
    fn push(&mut self, ctrl: &[DVec2]) {
        let end = ctrl[ctrl.len() - 1];
        let mut pts = vec![self.pos];
        pts.extend_from_slice(ctrl);
        let extent = pts.iter().map(|p| (*p - self.pos).length()).fold(0.0, f64::max);
        if extent <= self.tol {
            return;
        }
        self.cur.push(bezier(&pts, self.tol));
        self.pos = end;
    }

    fn finish(&mut self) {
        let mut c = std::mem::take(&mut self.cur);
        if (self.pos - self.start).length() > self.tol {
            c.push(Curve2::Line { a: self.pos, b: self.start });
        } else if let Some(last) = c.last_mut() {
            snap_end(last, self.start);
        }
        self.pos = self.start;
        if c.len() >= 2 && contour_signed_area(&c).abs() > self.tol * self.tol {
            self.contours.push(c);
        }
    }
}

/// Move the end point of `c` exactly onto `p`.
fn snap_end(c: &mut Curve2, p: DVec2) {
    match c {
        Curve2::Line { b, .. } => *b = p,
        Curve2::BSpline { control, .. } => {
            if let Some(l) = control.last_mut() {
                *l = p;
            }
        }
        _ => {}
    }
}

impl ttf_parser::OutlineBuilder for Collector {
    fn move_to(&mut self, x: f32, y: f32) {
        if !self.cur.is_empty() {
            self.finish();
        }
        self.start = self.map(x, y);
        self.pos = self.start;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.map(x, y);
        self.push(&[p]);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let c = [self.map(x1, y1), self.map(x, y)];
        self.push(&c);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let c = [self.map(x1, y1), self.map(x2, y2), self.map(x, y)];
        self.push(&c);
    }
    fn close(&mut self) {
        self.finish();
    }
}

/// Closed contours of glyph `gid` mapped by `xf` (font units → output units);
/// pieces smaller than `tol` (output units) are removed.
pub fn glyph_contours(face: &ttf_parser::Face, gid: ttf_parser::GlyphId, xf: Affine2, tol: f64) -> Vec<Vec<Curve2>> {
    let mut c = Collector { xf, tol, contours: vec![], cur: vec![], start: DVec2::ZERO, pos: DVec2::ZERO };
    if face.outline_glyph(gid, &mut c).is_some() && !c.cur.is_empty() {
        c.finish();
    }
    c.contours
}
