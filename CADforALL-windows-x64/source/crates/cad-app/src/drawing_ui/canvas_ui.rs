//! The sheet canvas: zoom / pan, clicks into tools, selection and dragging,
//! painting of the rendered sheet, highlights, snaps and previews.

use super::canvas::paint::{paint_graphics, paint_paper, SheetColors};
use super::canvas::CanvasXform;
use super::hit::{annotation_at, annotation_graphics, view_at, view_rect};
use super::placement::constrain_move;
use super::snap::snap_point;
use super::tools::views::{move_view, ClickOutcome, ToolCtx};
use super::tools::{annots, preview, views, DrawTool};
use super::{DragOp, DrawingEditor, DrawingEvent};
use crate::theme::Theme;
use cad_core::DVec2;
use cad_drawing::annotation::AnnotationKind;
use cad_drawing::render::render_drawing;
use cad_drawing::{Drawing, SourceBody};
use egui::{PointerButton, Sense, Stroke, Ui};

/// Snap / pick tolerance in screen points.
const PICK_PX: f32 = 8.0;

pub fn show(ed: &mut DrawingEditor, ui: &mut Ui, d: &mut Drawing, sources: &[SourceBody], theme: &Theme, out: &mut Vec<DrawingEvent>) {
    let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let rect = resp.rect;
    let dims = d.sheet.dimensions();
    if ed.fit_pending || dims != ed.sheet_dims {
        ed.xform = CanvasXform::fit(rect, dims.0, dims.1);
        ed.sheet_dims = dims;
        ed.fit_pending = false;
    }
    navigate(ed, ui, &resp);
    ed.cache.update_async(d, sources, ui.ctx());
    ed.cursor = resp.hover_pos().map(|p| ed.xform.to_sheet(p));
    keys(ed, ui, &resp, d, out);
    interact(ed, &resp, d, sources, out);

    let colors = SheetColors::from_theme(theme);
    painter.rect_filled(rect, 0.0, theme.ui.panel_bg);
    let painter = painter.with_clip_rect(rect);
    paint_paper(&painter, &ed.xform, dims.0, dims.1, &colors);
    let g = render_drawing(d, &ed.cache.geometries());
    paint_graphics(&painter, &ed.xform, &g, &colors, None);
    highlights(ed, &painter, d, &colors);
    if let Some(c) = ed.cursor {
        preview::paint(&painter, &ed.xform, &colors, &ed.tool, d, sources, &ed.form, c);
        snap_marker(ed, &painter, d, c, &colors);
    }
    overlay(ed, ui, &painter, rect, d, sources, theme);
}

fn navigate(ed: &mut DrawingEditor, ui: &Ui, resp: &egui::Response) {
    if resp.dragged_by(PointerButton::Middle) || resp.dragged_by(PointerButton::Secondary) {
        ed.xform.pan(resp.drag_delta());
    }
    if let Some(hp) = resp.hover_pos() {
        let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let factor = zoom * (scroll * 0.002).exp();
        if (factor - 1.0).abs() > 1e-4 {
            ed.xform.zoom_at(hp, factor);
        }
    }
}

fn keys(ed: &mut DrawingEditor, ui: &Ui, resp: &egui::Response, d: &mut Drawing, out: &mut Vec<DrawingEvent>) {
    if !resp.hovered() || ui.ctx().egui_wants_keyboard_input() {
        return;
    }
    let (esc, del) = ui.input(|i| (i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::Delete)));
    if esc {
        ed.handle_action(crate::input::Action::Escape, d, out);
    }
    if del {
        ed.handle_action(crate::input::Action::Delete, d, out);
    }
}

fn tol(ed: &DrawingEditor) -> f64 {
    ed.xform.sheet_len(PICK_PX)
}

fn interact(ed: &mut DrawingEditor, resp: &egui::Response, d: &mut Drawing, sources: &[SourceBody], out: &mut Vec<DrawingEvent>) {
    let pos = resp.interact_pointer_pos().map(|p| ed.xform.to_sheet(p));
    if resp.clicked_by(PointerButton::Primary)
        && let Some(p) = pos
    {
        if ed.tool == DrawTool::Select {
            select(ed, d, p, resp.ctx.input(|i| i.modifiers.shift || i.modifiers.command));
        } else {
            let tol = tol(ed);
            let mut tool = ed.tool.clone();
            let mut c = ToolCtx { drawing: d, cache: &ed.cache, sources, tol, form: &ed.form, note_text: &ed.note_text };
            let r: ClickOutcome = match tool {
                DrawTool::BaseView | DrawTool::Projected { .. } | DrawTool::Section { .. } | DrawTool::Detail { .. } => views::click(&mut tool, &mut c, p),
                _ => annots::click(&mut tool, &mut c, p),
            };
            ed.tool = tool;
            if let Some(v) = r.created_view {
                ed.sel.clear();
                ed.sel.views.push(v);
            }
            if r.changed {
                out.push(DrawingEvent::Changed);
            }
            out.push(DrawingEvent::Status(r.status.unwrap_or_else(|| ed.tool.hint().to_string())));
        }
    }
    drag(ed, resp, d, pos, out);
}

fn select(ed: &mut DrawingEditor, d: &Drawing, p: DVec2, additive: bool) {
    if !additive {
        ed.sel.clear();
    }
    if let Some(a) = annotation_at(d, p, tol(ed)) {
        toggle(&mut ed.sel.annotations, a);
    } else if let Some(v) = view_at(d, &ed.cache, p, 0.0) {
        toggle(&mut ed.sel.views, v);
    }
}

fn toggle<T: PartialEq>(v: &mut Vec<T>, x: T) {
    if let Some(i) = v.iter().position(|y| *y == x) {
        v.remove(i);
    } else {
        v.push(x);
    }
}

fn drag(ed: &mut DrawingEditor, resp: &egui::Response, d: &mut Drawing, pos: Option<DVec2>, out: &mut Vec<DrawingEvent>) {
    if resp.drag_started_by(PointerButton::Primary)
        && ed.tool == DrawTool::Select
        && let Some(p) = pos
    {
        let start = ed.xform.to_sheet(resp.ctx.input(|i| i.pointer.press_origin()).unwrap_or(ed.xform.to_screen(p)));
        if let Some(a) = annotation_at(d, start, tol(ed)).and_then(|id| d.annotations.iter().find(|x| x.id == id)) {
            ed.sel.clear();
            ed.sel.annotations.push(a.id);
            ed.drag = Some(DragOp::Annotation { id: a.id, start, original: a.kind.clone(), moved: false });
        } else if let Some(v) = view_at(d, &ed.cache, start, 0.0) {
            ed.sel.clear();
            ed.sel.views.push(v);
            ed.drag = Some(DragOp::View { id: v, last: start, moved: false });
        }
    }
    if resp.dragged_by(PointerButton::Primary)
        && let (Some(op), Some(p)) = (ed.drag.as_mut(), pos)
    {
        match op {
            DragOp::View { id, last, moved } => {
                if let Ok(v) = d.view(*id) {
                    let parent_pos = v.kind.parent().and_then(|pid| d.view(pid).ok()).map(|pv| pv.position);
                    let wanted = v.position + (p - *last);
                    let target = constrain_move(&v.kind, parent_pos, wanted);
                    let delta = target - v.position;
                    move_view(d, *id, delta);
                    *last = p;
                    *moved |= delta.length_squared() > 0.0;
                }
            }
            DragOp::Annotation { id, start, original, moved } => {
                if let Some(i) = d.annotations.iter().position(|a| a.id == *id) {
                    let view = d.annotations[i].view.and_then(|v| d.view(v).ok()).cloned();
                    if let Some(k) = moved_annotation(original, view.as_ref(), p - *start) {
                        d.annotations[i].kind = k;
                        *moved = true;
                    }
                }
            }
        }
    }
    if resp.drag_stopped()
        && let Some(op) = ed.drag.take()
        && matches!(op, DragOp::View { moved: true, .. } | DragOp::Annotation { moved: true, .. })
    {
        out.push(DrawingEvent::Changed);
    }
}

/// Dragging an annotation: notes move, linear dimensions change their offset,
/// angle dimensions their radius.
pub fn moved_annotation(orig: &AnnotationKind, view: Option<&cad_drawing::View>, delta: DVec2) -> Option<AnnotationKind> {
    let scale = view.map(|v| v.scale).unwrap_or(1.0);
    let mut k = orig.clone();
    match &mut k {
        AnnotationKind::Note { position, .. } => position.local += delta / scale,
        AnnotationKind::Leader { points, .. } => points.iter_mut().skip(1).for_each(|p| p.local += delta / scale),
        AnnotationKind::Linear { p1, p2, orientation, offset, .. } => {
            let map = |p: DVec2| view.map(|v| v.to_sheet(p)).unwrap_or(p);
            let (q1, q2) = (map(p1.local), map(p2.local));
            let n = super::dims::linear_normal(q1, q2, *orientation);
            if matches!(orientation, cad_drawing::annotation::LinearOrientation::Aligned) {
                *offset += delta.dot(n);
            } else {
                let (a, b) = (q1.dot(n), q2.dot(n));
                let (lo, hi) = (a.min(b), a.max(b));
                let old_line = if *offset >= 0.0 { hi } else { lo } + *offset;
                *offset = super::dims::linear_offset_from_coord(lo, hi, old_line + delta.dot(n));
            }
        }
        AnnotationKind::Angle { radius, .. } => *radius = (*radius + delta.length() * delta.x.signum()).max(3.0),
        _ => return None,
    }
    Some(k)
}

fn highlights(ed: &DrawingEditor, painter: &egui::Painter, d: &Drawing, colors: &SheetColors) {
    for v in d.views.iter().filter(|v| ed.sel.views.contains(&v.id)) {
        let (lo, hi) = view_rect(v, &ed.cache);
        let r = egui::Rect::from_two_pos(ed.xform.to_screen(lo - DVec2::splat(2.0)), ed.xform.to_screen(hi + DVec2::splat(2.0)));
        painter.rect_stroke(r, 2.0, Stroke::new(1.5, colors.selection), egui::StrokeKind::Middle);
    }
    for (i, a) in d.annotations.iter().enumerate() {
        if ed.sel.annotations.contains(&a.id) {
            paint_graphics(painter, &ed.xform, &annotation_graphics(d, i), colors, Some(colors.selection));
        }
    }
    if ed.tool == DrawTool::Select
        && ed.drag.is_none()
        && let Some(c) = ed.cursor
    {
        if let Some(i) = annotation_at(d, c, tol(ed)).and_then(|id| d.annotations.iter().position(|a| a.id == id)) {
            paint_graphics(painter, &ed.xform, &annotation_graphics(d, i), colors, Some(colors.hover));
        } else if let Some(v) = view_at(d, &ed.cache, c, 0.0).and_then(|id| d.view(id).ok()) {
            let (lo, hi) = view_rect(v, &ed.cache);
            let r = egui::Rect::from_two_pos(ed.xform.to_screen(lo - DVec2::splat(2.0)), ed.xform.to_screen(hi + DVec2::splat(2.0)));
            painter.rect_stroke(r, 2.0, Stroke::new(1.0, colors.hover), egui::StrokeKind::Middle);
        }
    }
}

/// Show the snap point under the cursor while a geometry tool is active.
fn snap_marker(ed: &DrawingEditor, painter: &egui::Painter, d: &Drawing, c: DVec2, colors: &SheetColors) {
    let wants = matches!(ed.tool, DrawTool::Dim { .. } | DrawTool::CenterMark | DrawTool::Centerline { .. } | DrawTool::Section { .. } | DrawTool::Detail { .. });
    if !wants {
        return;
    }
    let Some(v) = view_at(d, &ed.cache, c, tol(ed)).and_then(|id| d.view(id).ok()) else { return };
    let Some(f) = ed.cache.features(v.id) else { return };
    if let Some(s) = snap_point(f, v, c, tol(ed)) {
        let p = ed.xform.to_screen(v.to_sheet(s.local));
        painter.circle_stroke(p, 5.0, Stroke::new(2.0, colors.hover));
        painter.text(p + egui::vec2(8.0, -8.0), egui::Align2::LEFT_BOTTOM, s.kind.label(), egui::FontId::proportional(14.0), colors.hover);
    } else if let Some(e) = super::snap::pick_edge(f, v, c, tol(ed)) {
        match e {
            super::snap::EdgePick::Line { a, b } => {
                painter.line_segment([ed.xform.to_screen(v.to_sheet(a)), ed.xform.to_screen(v.to_sheet(b))], Stroke::new(3.0, colors.hover));
            }
            super::snap::EdgePick::Circle { center, radius } => {
                painter.circle_stroke(ed.xform.to_screen(v.to_sheet(center)), ed.xform.len(radius * v.scale), Stroke::new(3.0, colors.hover));
            }
        }
    }
}

fn overlay(ed: &DrawingEditor, ui: &Ui, painter: &egui::Painter, rect: egui::Rect, d: &Drawing, sources: &[SourceBody], theme: &Theme) {
    let font = egui::FontId::proportional(14.0);
    let mut y = rect.top() + 8.0;
    let mut line = |t: &str, c: egui::Color32| {
        painter.text(egui::pos2(rect.left() + 10.0, y), egui::Align2::LEFT_TOP, t, font.clone(), c);
        y += 20.0;
    };
    line(&format!("{} — {}", ed.tool.label(), ed.tool.hint()), theme.ui.text_weak);
    if ed.cache.is_busy() {
        line("Computing views…", theme.ui.info);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
    if sources.is_empty() {
        line("The source part studio has no bodies", theme.ui.warning);
    }
    for (id, (_, e)) in &ed.cache.errors {
        let name = d.view(*id).map(|v| v.label.clone()).unwrap_or_default();
        line(&format!("View {name} failed: {e}"), theme.ui.error);
    }
    if let Some(c) = ed.cursor {
        painter.text(rect.right_bottom() - egui::vec2(10.0, 8.0), egui::Align2::RIGHT_BOTTOM, format!("{:.1}, {:.1} mm", c.x, c.y), font, theme.ui.text_weak);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_drawing::annotation::{AnchorPoint, LinearOrientation};

    #[test]
    fn dragging_annotations() {
        let lin = AnnotationKind::Linear { p1: AnchorPoint::new(0.0, 0.0), p2: AnchorPoint::new(10.0, 0.0), orientation: LinearOrientation::Horizontal, offset: 5.0, text_override: None };
        let AnnotationKind::Linear { offset, .. } = moved_annotation(&lin, None, DVec2::new(3.0, 2.0)).unwrap() else { panic!() };
        assert!((offset - 7.0).abs() < 1e-12);
        let note = AnnotationKind::Note { position: AnchorPoint::new(1.0, 1.0), text: "x".into(), height: 0.0 };
        let AnnotationKind::Note { position, .. } = moved_annotation(&note, None, DVec2::new(3.0, 2.0)).unwrap() else { panic!() };
        assert_eq!(position.local, DVec2::new(4.0, 3.0));
        assert!(moved_annotation(&AnnotationKind::CenterMark { center: AnchorPoint::new(0.0, 0.0), size: 1.0 }, None, DVec2::X).is_none());
    }
}
