//! Rubber-band previews of the active tool.

use super::views::{projected_target, BaseViewForm};
use super::{annots, DrawTool};
use crate::drawing_ui::canvas::paint::{paint_graphics, SheetColors};
use crate::drawing_ui::canvas::CanvasXform;
use crate::drawing_ui::placement::{model_extent, snap_line};
use crate::drawing_ui::snap::to_local;
use cad_core::DVec2;
use cad_drawing::annotation::render_annotation;
use cad_drawing::render::SheetGraphics;
use cad_drawing::view::projected_frame;
use cad_drawing::{Annotation, Drawing, SourceBody, ViewFrame};
use egui::{Painter, Stroke};

fn rect(painter: &Painter, x: &CanvasXform, center: DVec2, ext: Option<(DVec2, DVec2)>, scale: f64, colors: &SheetColors) {
    let (lo, hi) = ext.unwrap_or((DVec2::splat(-10.0), DVec2::splat(10.0)));
    let r = egui::Rect::from_two_pos(x.to_screen(center + lo * scale), x.to_screen(center + hi * scale));
    painter.rect_stroke(r, 0.0, Stroke::new(1.5, colors.preview), egui::StrokeKind::Middle);
}

fn polyline(painter: &Painter, x: &CanvasXform, pts: &[DVec2], colors: &SheetColors) {
    painter.add(egui::Shape::line(pts.iter().map(|p| x.to_screen(*p)).collect(), Stroke::new(1.5, colors.preview)));
}

/// Model extent of a view frame at the given scale (for placement previews).
fn extent(sources: &[SourceBody], f: &ViewFrame) -> Option<(DVec2, DVec2)> {
    model_extent(sources, f)
}

#[allow(clippy::too_many_arguments)]
pub fn paint(painter: &Painter, x: &CanvasXform, colors: &SheetColors, tool: &DrawTool, d: &Drawing, sources: &[SourceBody], form: &BaseViewForm, cursor: DVec2) {
    match tool {
        DrawTool::BaseView => {
            let f = form.orientation().frame();
            rect(painter, x, cursor, extent(sources, &f), form.effective_scale(d, sources), colors);
        }
        DrawTool::Projected { parent: Some(pid) } => {
            let (Some((side, pos)), Ok(pf), Ok(pv)) = (projected_target(d, *pid, cursor), d.view_frame(*pid), d.view(*pid)) else { return };
            let f = projected_frame(&pf, side, d.projection);
            rect(painter, x, pos, extent(sources, &f), pv.scale, colors);
            polyline(painter, x, &[pv.position, pos], colors);
        }
        DrawTool::Section { parent: Some(pid), line } => {
            let Ok(pv) = d.view(*pid) else { return };
            match line[..] {
                [a] => {
                    let b = snap_line(a, to_local(pv, cursor));
                    polyline(painter, x, &[pv.to_sheet(a), pv.to_sheet(b)], colors);
                }
                [a, b, ..] => {
                    polyline(painter, x, &[pv.to_sheet(a), pv.to_sheet(b)], colors);
                    rect(painter, x, crate::drawing_ui::tools::views::section_position(d, *pid, [a, b], cursor), None, 1.0, colors);
                }
                _ => {}
            }
        }
        DrawTool::Detail { parent: Some(pid), center: Some(c), radius } => {
            let Ok(pv) = d.view(*pid) else { return };
            let r = radius.unwrap_or_else(|| (to_local(pv, cursor) - *c).length());
            painter.circle_stroke(x.to_screen(pv.to_sheet(*c)), x.len(r * pv.scale), Stroke::new(1.5, colors.preview));
            if radius.is_some() {
                painter.circle_stroke(x.to_screen(cursor), x.len(r * pv.scale * 2.0), Stroke::new(1.0, colors.preview));
            }
        }
        _ => {
            if let Some((vid, kind)) = annots::preview(tool, d, cursor) {
                let a = Annotation { id: 0, view: Some(vid), kind };
                let mut g = SheetGraphics::default();
                render_annotation(&a, d.view(vid).ok(), &d.dim_style, &mut g);
                paint_graphics(painter, x, &g, colors, Some(colors.preview));
            }
        }
    }
}
