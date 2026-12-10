//! Legend of an analysis overlay, painted in the viewport's top-left corner.

use crate::scene::analysis::AnalysisOverlay;
use crate::theme::Theme;
use egui::{Align2, FontId, Pos2, Rect, Stroke, Vec2};

pub fn paint(painter: &egui::Painter, rect: Rect, a: &AnalysisOverlay, theme: &Theme) {
    let font = FontId::proportional(13.0);
    let line = 18.0;
    let rows = 1 + a.legend.len() + a.notes.len();
    let width = a
        .legend
        .iter()
        .map(|l| l.1.len() + 3)
        .chain(a.notes.iter().map(|n| n.len()))
        .chain(std::iter::once(a.title.len()))
        .max()
        .unwrap_or(10) as f32
        * 7.2
        + 16.0;
    let bg = Rect::from_min_size(rect.min + Vec2::new(10.0, 10.0), Vec2::new(width, rows as f32 * line + 10.0));
    painter.rect(bg, 4.0, theme.ui.window_bg.gamma_multiply(0.92), Stroke::new(1.0, theme.ui.border), egui::StrokeKind::Inside);
    let mut y = bg.min.y + 6.0;
    let x = bg.min.x + 8.0;
    painter.text(Pos2::new(x, y), Align2::LEFT_TOP, &a.title, FontId::proportional(14.0), theme.ui.text);
    y += line;
    for (c, label) in &a.legend {
        painter.rect_filled(Rect::from_min_size(Pos2::new(x, y + 2.0), Vec2::splat(12.0)), 2.0, *c);
        painter.text(Pos2::new(x + 18.0, y), Align2::LEFT_TOP, label, font.clone(), theme.ui.text);
        y += line;
    }
    for n in &a.notes {
        painter.text(Pos2::new(x, y), Align2::LEFT_TOP, n, font.clone(), theme.ui.text_weak);
        y += line;
    }
}
