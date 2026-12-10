//! Builds the egui [`Style`] from a [`Theme`] and the font settings.
//!
//! Enforced rules: every text style >= [`MIN_FONT_SIZE`], buttons always have a
//! fill distinct from the panel background plus a border stroke and distinct
//! hover/pressed states.

use super::color_util::ensure_contrast;
use super::Theme;
use crate::settings::fonts::FontSettings;
use egui::{epaint::Shadow, CornerRadius, FontFamily, FontId, Stroke, Style, TextStyle, Visuals};

pub const MIN_FONT_SIZE: f32 = 14.0;

pub fn build_style(theme: &Theme, fonts: &FontSettings) -> Style {
    let mut style = Style { visuals: build_visuals(theme), text_styles: text_styles(fonts), ..Style::default() };
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.interact_size.y = 26.0;
    style.spacing.menu_margin = egui::Margin::same(6);
    style
}

/// Text styles with the minimum size enforced.
pub fn text_styles(f: &FontSettings) -> std::collections::BTreeMap<TextStyle, FontId> {
    let p = |s: f32| FontId::new(s.max(MIN_FONT_SIZE), FontFamily::Proportional);
    let m = |s: f32| FontId::new(s.max(MIN_FONT_SIZE), FontFamily::Monospace);
    [
        (TextStyle::Small, p(f.small_size)),
        (TextStyle::Body, p(f.body_size)),
        (TextStyle::Button, p(f.button_size)),
        (TextStyle::Heading, p(f.heading_size)),
        (TextStyle::Monospace, m(f.monospace_size)),
    ]
    .into()
}

fn widget(
    fill: egui::Color32,
    stroke: egui::Color32,
    text: egui::Color32,
    radius: f32,
    stroke_w: f32,
    expansion: f32,
) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(stroke_w, stroke),
        corner_radius: CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8),
        fg_stroke: Stroke::new(1.5, text),
        expansion,
    }
}

pub fn build_visuals(t: &Theme) -> Visuals {
    let u = &t.ui;
    let mut v = if t.dark { Visuals::dark() } else { Visuals::light() };
    let r = t.corner_radius;
    let sw = t.button_stroke_width.max(1.0);
    // Buttons must stand out from the panel.
    let fill = ensure_contrast(u.button_fill, u.panel_bg, 0.08);
    let hover = ensure_contrast(u.button_hover, fill, 0.04);
    let active = ensure_contrast(u.button_active, fill, 0.06);

    v.override_text_color = None;
    v.widgets.noninteractive = widget(u.panel_bg, u.border, u.text, r, 1.0, 0.0);
    v.widgets.inactive = widget(fill, u.button_stroke, u.button_text, r, sw, 0.0);
    v.widgets.hovered = widget(hover, u.accent, u.button_text, r, sw + 0.5, 1.0);
    v.widgets.active = widget(active, u.accent, u.button_text, r, sw + 0.5, 1.0);
    v.widgets.open = widget(active, u.accent, u.button_text, r, sw, 0.0);
    v.selection.bg_fill = u.selection_bg;
    v.selection.stroke = Stroke::new(1.5, u.text);
    v.hyperlink_color = u.hyperlink;
    v.faint_bg_color = u.faint_bg;
    v.extreme_bg_color = u.extreme_bg;
    v.text_edit_bg_color = Some(u.extreme_bg);
    v.warn_fg_color = u.warning;
    v.error_fg_color = u.error;
    v.window_fill = u.window_bg;
    v.window_stroke = Stroke::new(1.0, u.border);
    v.window_corner_radius = CornerRadius::same((r * 1.5).round() as u8);
    v.menu_corner_radius = CornerRadius::same(r.round() as u8);
    v.panel_fill = u.panel_bg;
    v.window_shadow = Shadow { offset: [2, 6], blur: 16, spread: 0, color: egui::Color32::from_black_alpha(90) };
    v.popup_shadow = Shadow { offset: [2, 4], blur: 10, spread: 0, color: egui::Color32::from_black_alpha(80) };
    v.button_frame = true;
    v.collapsing_header_frame = false;
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn min_font_size_enforced() {
        let f = FontSettings { small_size: 8.0, monospace_size: 9.0, ..Default::default() };
        for (_, id) in text_styles(&f) {
            assert!(id.size >= MIN_FONT_SIZE);
        }
    }

    #[test]
    fn buttons_differ_from_panel() {
        let mut t = Theme::default();
        t.ui.button_fill = t.ui.panel_bg;
        let v = build_visuals(&t);
        assert_ne!(v.widgets.inactive.bg_fill, t.ui.panel_bg);
        assert!(v.widgets.inactive.bg_stroke.width >= 1.0);
    }
}
