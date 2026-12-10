//! Sheet border and title block.

use super::{LineStyle, Primitive, SheetGraphics, TextAlign};
use crate::drawing::Drawing;
use crate::title_block::format_scale;
use cad_core::DVec2;

const ROW_H: f64 = 7.0;

fn rect(g: &mut SheetGraphics, lo: DVec2, hi: DVec2, style: LineStyle) {
    g.items.push(Primitive::Polyline { points: vec![lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)], closed: true, style });
}

/// Border inside the margins and a title block in the bottom-right corner.
pub fn render_sheet_frame(d: &Drawing, g: &mut SheetGraphics) {
    let (lo, hi) = d.sheet.frame();
    let (lo, hi) = (DVec2::from(lo), DVec2::from(hi));
    rect(g, lo, hi, LineStyle::Border);
    let scale = d.views.first().map(|v| format_scale(v.scale)).unwrap_or_default();
    let rows = d.title_block.rows(&scale);
    let width = (hi.x - lo.x).min(170.0);
    let label_w = 28.0;
    let tb_lo = DVec2::new(hi.x - width, lo.y);
    let tb_hi = DVec2::new(hi.x, lo.y + ROW_H * rows.len() as f64);
    rect(g, tb_lo, tb_hi, LineStyle::Border);
    g.line(DVec2::new(tb_lo.x + label_w, tb_lo.y), DVec2::new(tb_lo.x + label_w, tb_hi.y), LineStyle::Dimension);
    for (i, (label, value)) in rows.iter().rev().enumerate() {
        let y = tb_lo.y + ROW_H * i as f64;
        if i > 0 {
            g.line(DVec2::new(tb_lo.x, y), DVec2::new(tb_hi.x, y), LineStyle::Dimension);
        }
        g.text(DVec2::new(tb_lo.x + 2.0, y + 2.3), *label, 2.0, 0.0, TextAlign::Left);
        if !value.is_empty() {
            g.text(DVec2::new(tb_lo.x + label_w + 2.0, y + 2.0), value.clone(), 3.0, 0.0, TextAlign::Left);
        }
    }
}
