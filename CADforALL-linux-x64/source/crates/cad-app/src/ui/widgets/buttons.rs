//! Buttons that clearly look like buttons: fill, border, hover and pressed states.

use crate::icons::{self, Icon};
use crate::theme::Theme;
use egui::{Align2, FontId, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

fn colors(theme: &Theme, resp: &Response, selected: bool) -> (egui::Color32, Stroke) {
    let u = &theme.ui;
    let w = theme.button_stroke_width.max(1.0);
    if !resp.enabled() {
        return (u.button_fill.gamma_multiply(0.5), Stroke::new(w, u.button_stroke.gamma_multiply(0.5)));
    }
    if resp.is_pointer_button_down_on() || selected {
        (u.button_active, Stroke::new(w + 0.5, u.accent))
    } else if resp.hovered() {
        (u.button_hover, Stroke::new(w + 0.5, u.accent))
    } else {
        (u.button_fill, Stroke::new(w, u.button_stroke))
    }
}

/// Square icon-only button with tooltip.
pub fn icon_button(ui: &mut Ui, icon: Icon, tooltip: &str, theme: &Theme) -> Response {
    let size = Vec2::splat(30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (fill, stroke) = colors(theme, &resp, false);
    let p = ui.painter();
    p.rect(rect, theme.corner_radius, fill, stroke, StrokeKind::Inside);
    let col = if resp.enabled() { theme.ui.button_text } else { theme.ui.text_weak };
    icons::paint(p, rect.shrink(5.0), icon, col, theme.ui.accent);
    resp.on_hover_text(tooltip)
}

/// Toolbar button: icon above a label (label optional), Onshape style.
#[allow(clippy::too_many_arguments)]
pub fn tool_button(ui: &mut Ui, icon: Icon, label: &str, tooltip: &str, selected: bool, show_label: bool, icon_size: f32, theme: &Theme) -> Response {
    let font = FontId::proportional(14.0);
    let (rect, resp) = ui.allocate_exact_size(tool_button_size(ui, label, show_label, icon_size), Sense::click());
    let (fill, stroke) = colors(theme, &resp, selected);
    let p = ui.painter();
    p.rect(rect, theme.corner_radius, fill, stroke, StrokeKind::Inside);
    let icon_rect = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.min.y + 5.0 + icon_size / 2.0), Vec2::splat(icon_size));
    let col = if resp.enabled() { theme.ui.button_text } else { theme.ui.text_weak };
    icons::paint(p, icon_rect, icon, col, theme.ui.accent);
    if show_label {
        p.text(egui::pos2(rect.center().x, rect.max.y - 4.0), Align2::CENTER_BOTTOM, label, font, col);
    }
    resp.on_hover_text(tooltip)
}

/// Size [`tool_button`] will allocate (used to lay out wrapped toolbars).
pub fn tool_button_size(ui: &Ui, label: &str, show_label: bool, icon_size: f32) -> Vec2 {
    let label_w = if show_label {
        ui.ctx().fonts_mut(|f| f.layout_no_wrap(label.to_owned(), FontId::proportional(14.0), egui::Color32::WHITE).size().x)
    } else {
        0.0
    };
    let w = (icon_size + 12.0).max(label_w + 10.0);
    let h = icon_size + 10.0 + if show_label { 18.0 } else { 0.0 };
    Vec2::new(w, h)
}

/// Text button with an icon on the left.
pub fn icon_text_button(ui: &mut Ui, icon: Icon, label: &str, theme: &Theme) -> Response {
    let font = FontId::proportional(15.0);
    let tw = ui.fonts_mut(|f| f.layout_no_wrap(label.to_owned(), font.clone(), theme.ui.button_text).size().x);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tw + 40.0, 30.0), Sense::click());
    let (fill, stroke) = colors(theme, &resp, false);
    let p = ui.painter();
    p.rect(rect, theme.corner_radius, fill, stroke, StrokeKind::Inside);
    icons::paint(p, egui::Rect::from_min_size(rect.min + egui::vec2(6.0, 5.0), Vec2::splat(20.0)), icon, theme.ui.button_text, theme.ui.accent);
    p.text(egui::pos2(rect.min.x + 32.0, rect.center().y), Align2::LEFT_CENTER, label, font, theme.ui.button_text);
    resp
}
