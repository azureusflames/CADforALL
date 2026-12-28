//! Tiny drawing helper: unit-square coordinates (0..1, y down) mapped into a rect.

use egui::{epaint::PathShape, Color32, Painter, Pos2, Rect, Shape, Stroke};

pub struct Pen<'a> {
    pub painter: &'a Painter,
    pub rect: Rect,
    pub color: Color32,
    pub accent: Color32,
    pub width: f32,
}

impl Pen<'_> {
    pub fn p(&self, x: f32, y: f32) -> Pos2 {
        self.rect.min + egui::vec2(x * self.rect.width(), y * self.rect.height())
    }
    fn s(&self, v: f32) -> f32 {
        v * self.rect.width().min(self.rect.height())
    }
    pub fn stroke(&self) -> Stroke {
        Stroke::new(self.width, self.color)
    }
    pub fn accent_stroke(&self) -> Stroke {
        Stroke::new(self.width, self.accent)
    }

    pub fn line(&self, pts: &[(f32, f32)]) {
        self.line_c(pts, self.color);
    }
    pub fn line_c(&self, pts: &[(f32, f32)], c: Color32) {
        let pts: Vec<Pos2> = pts.iter().map(|(x, y)| self.p(*x, *y)).collect();
        self.painter.add(Shape::line(pts, Stroke::new(self.width, c)));
    }
    pub fn accent_line(&self, pts: &[(f32, f32)]) {
        self.line_c(pts, self.accent);
    }
    pub fn dashed(&self, a: (f32, f32), b: (f32, f32)) {
        let pts = [self.p(a.0, a.1), self.p(b.0, b.1)];
        self.painter.extend(Shape::dashed_line(&pts, self.stroke(), self.s(0.1), self.s(0.07)));
    }
    pub fn closed(&self, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|(x, y)| self.p(*x, *y)).collect();
        self.painter.add(Shape::closed_line(pts, self.stroke()));
    }
    pub fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.closed(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
    }
    /// Filled convex polygon (fill colour with alpha) with outline.
    pub fn poly(&self, pts: &[(f32, f32)], fill: Color32) {
        let pts: Vec<Pos2> = pts.iter().map(|(x, y)| self.p(*x, *y)).collect();
        self.painter.add(Shape::Path(PathShape::convex_polygon(pts, fill, self.stroke())));
    }
    pub fn fill_rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, fill: Color32) {
        self.poly(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], fill);
    }
    pub fn circle(&self, c: (f32, f32), r: f32) {
        self.painter.circle_stroke(self.p(c.0, c.1), self.s(r), self.stroke());
    }
    pub fn accent_circle(&self, c: (f32, f32), r: f32) {
        self.painter.circle_stroke(self.p(c.0, c.1), self.s(r), self.accent_stroke());
    }
    pub fn dot(&self, c: (f32, f32), r: f32) {
        self.painter.circle_filled(self.p(c.0, c.1), self.s(r), self.color);
    }
    pub fn accent_dot(&self, c: (f32, f32), r: f32) {
        self.painter.circle_filled(self.p(c.0, c.1), self.s(r), self.accent);
    }
    /// Arc from angle a0 to a1 (radians, y down so positive is clockwise on screen).
    pub fn arc(&self, c: (f32, f32), r: f32, a0: f32, a1: f32) {
        self.arc_c(c, r, a0, a1, self.color);
    }
    pub fn accent_arc(&self, c: (f32, f32), r: f32, a0: f32, a1: f32) {
        self.arc_c(c, r, a0, a1, self.accent);
    }
    fn arc_c(&self, c: (f32, f32), r: f32, a0: f32, a1: f32, col: Color32) {
        let n = 24;
        let pts: Vec<(f32, f32)> = (0..=n)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / n as f32;
                (c.0 + r * a.cos(), c.1 + r * a.sin())
            })
            .collect();
        self.line_c(&pts, col);
    }
    pub fn arrow(&self, a: (f32, f32), b: (f32, f32)) {
        self.line(&[a, b]);
        let d = (b.0 - a.0, b.1 - a.1);
        let l = (d.0 * d.0 + d.1 * d.1).sqrt().max(1e-6);
        let (ux, uy) = (d.0 / l * 0.15, d.1 / l * 0.15);
        self.line(&[(b.0 - ux - uy * 0.7, b.1 - uy + ux * 0.7), b, (b.0 - ux + uy * 0.7, b.1 - uy - ux * 0.7)]);
    }
    pub fn text(&self, c: (f32, f32), s: &str, size: f32) {
        self.painter.text(
            self.p(c.0, c.1),
            egui::Align2::CENTER_CENTER,
            s,
            egui::FontId::proportional(self.s(size).max(8.0)),
            self.color,
        );
    }
    pub fn fill_alpha(&self) -> Color32 {
        self.accent.gamma_multiply(0.35)
    }
}
