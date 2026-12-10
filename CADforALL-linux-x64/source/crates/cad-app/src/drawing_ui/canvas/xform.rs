//! Sheet ↔ screen mapping with zoom and pan. Sheet coordinates are mm with
//! the origin at the bottom-left corner and y up; screen y grows downward.

use cad_core::DVec2;
use egui::{Pos2, Rect, Vec2};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasXform {
    /// Screen position of the sheet origin (bottom-left corner).
    pub origin: Pos2,
    /// Screen points per sheet millimetre.
    pub zoom: f32,
}

impl Default for CanvasXform {
    fn default() -> Self {
        CanvasXform { origin: Pos2::new(0.0, 400.0), zoom: 1.0 }
    }
}

impl CanvasXform {
    /// Fit a `w`×`h` mm sheet into `rect` with a margin.
    pub fn fit(rect: Rect, w: f64, h: f64) -> Self {
        let zoom = ((rect.width() / w as f32).min(rect.height() / h as f32) * 0.92).max(1e-3);
        let size = Vec2::new(w as f32 * zoom, h as f32 * zoom);
        let min = rect.center() - size * 0.5;
        CanvasXform { origin: Pos2::new(min.x, min.y + size.y), zoom }
    }
    pub fn to_screen(&self, p: DVec2) -> Pos2 {
        Pos2::new(self.origin.x + p.x as f32 * self.zoom, self.origin.y - p.y as f32 * self.zoom)
    }
    pub fn to_sheet(&self, p: Pos2) -> DVec2 {
        DVec2::new(((p.x - self.origin.x) / self.zoom) as f64, ((self.origin.y - p.y) / self.zoom) as f64)
    }
    /// Screen length of `mm` sheet millimetres.
    pub fn len(&self, mm: f64) -> f32 {
        mm as f32 * self.zoom
    }
    /// Sheet length of `px` screen points.
    pub fn sheet_len(&self, px: f32) -> f64 {
        (px / self.zoom) as f64
    }
    /// Zoom by `factor` keeping the sheet point under `anchor` fixed.
    pub fn zoom_at(&mut self, anchor: Pos2, factor: f32) {
        let new_zoom = (self.zoom * factor).clamp(0.05, 400.0);
        let k = new_zoom / self.zoom;
        self.origin = anchor + (self.origin - anchor) * k;
        self.zoom = new_zoom;
    }
    pub fn pan(&mut self, delta: Vec2) {
        self.origin += delta;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_fit_and_zoom() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(840.0, 594.0));
        let x = CanvasXform::fit(rect, 420.0, 297.0);
        let c = x.to_screen(DVec2::new(210.0, 148.5));
        assert!((c - rect.center()).length() < 1e-3);
        let p = DVec2::new(12.5, 40.0);
        assert!((x.to_sheet(x.to_screen(p)) - p).length() < 1e-4);
        let mut z = x;
        let anchor = Pos2::new(300.0, 200.0);
        let before = z.to_sheet(anchor);
        z.zoom_at(anchor, 2.0);
        assert!((z.to_sheet(anchor) - before).length() < 1e-4);
        assert!((z.zoom - 2.0 * x.zoom).abs() < 1e-5);
    }
}
